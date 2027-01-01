package login

import (
	"context"
	"crypto/subtle"
	"encoding/json"
	"fmt"
	"log"
	"net/http"
	"os"
	"strings"

	"github.com/book_legion-tribune_logistica/internal/storage"
	"github.com/go-chi/chi/v5"
)

type LoginRequest struct {
	Username string `json:"username"`
	Password string `json:"password"`
}

type LoginResponse struct {
	AuthToken    string `json:"auth_token"`
	RefreshToken string `json:"refresh_token"`
	Pin          string `json:"pin"`
	ExpiresIn    int    `json:"expires_in"`
}

type RegisterRequest struct {
	Username string `json:"username"`
	Password string `json:"password"`
	Pin      string `json:"pin"`
}

type ChangePinRequest struct {
	Pin string `json:"pin"`
}

type RegisterResponse struct {
	Success bool   `json:"success"`
	Message string `json:"message"`
}

type RefreshRequest struct {
	Username     string `json:"username"`
	RefreshToken string `json:"refresh_token"`
}

type RefreshResponse struct {
	AuthToken string `json:"auth_token"`
	ExpiresIn int    `json:"expires_in"`
}

type handler struct {
	store      *storage.SQLStorage
	adminToken string
}

func UseLogin(r chi.Router, store *storage.SQLStorage) error {
	if err := CreateTables(store); err != nil {
		return fmt.Errorf("creating login tables: %w", err)
	}

	h := handler{
		store:      store,
		adminToken: os.Getenv("TRIBUNE_LOGISTICA_ADMIN_TOKEN"),
	}

	r.Post("/register", h.register)
	r.Post("/login", h.login)
	r.Post("/changepin", h.changePin)
	r.Post("/refreshtoken", h.refreshToken)

	r.Group(func(r chi.Router) {
		r.Use(h.AccessCheck)
		r.Post("/changepin", h.changePin)
	})
	return nil
}

func AuthCheck(w http.ResponseWriter, r *http.Request) (User, bool) {
	token, ok := bearerToken(r)
	if !ok {
		http.Error(w, "Missing or invalid Authorization header", http.StatusUnauthorized)
		return User{}, false
	}
	user, err := VerifyUserSession(token)
	if err != nil {
		http.Error(w, "Unauthorized", http.StatusUnauthorized)
		return User{}, false
	}

	return user, true
}

func (h handler) BookAccessCheck(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		user, ok := r.Context().Value(userContextKey).(User)
		if !ok {
			http.Error(w, "Unauthorized", http.StatusUnauthorized)
			return
		}

		bookID := chi.URLParam(r, "bookID")
		pin := r.Header.Get("Pin")

		if bookID == "" {
			http.Error(w, "Book ID missing", http.StatusBadRequest)
			return
		}

		access, err := UserHasAccess(user, pin, bookID, h.store)
		if err != nil || !access {
			log.Printf(
				"[BookAccessCheck] No access for user %q and book %q: %v",
				user.Username, bookID, err,
			)
			http.Error(w, "Book not found", http.StatusNotFound)
			return
		}

		next.ServeHTTP(w, r)
	})
}

type contextKey string

const userContextKey contextKey = "user"

func (h handler) AccessCheck(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		user, ok := AuthCheck(w, r)
		if !ok {
			log.Printf(
				"[AccessCheck Middleware] Request check failed for user %v\n",
				user.Username,
			)
			return
		}
		ctx := context.WithValue(r.Context(), userContextKey, user)
		next.ServeHTTP(w, r.WithContext(ctx))
	})
}

func (h handler) register(w http.ResponseWriter, r *http.Request) {
	if !h.isAdmin(r) {
		http.Error(w, "Unauthorized", http.StatusUnauthorized)
		return
	}
	req, ok := decode[RegisterRequest](w, r)
	if !ok {
		return
	}
	if req.Username == "" || req.Password == "" || req.Pin == "" {
		http.Error(w, "Username, password, and pin required", http.StatusBadRequest)
		return
	}
	user, err := NewUser(req.Username, req.Password, req.Pin)
	if err != nil {
		http.Error(w, "Could not create a user", http.StatusInternalServerError)
		return
	}
	if err := InsertUser(h.store, user); err != nil {
		log.Printf("[login] saving user: %v", err)
		http.Error(w, "Could not save user", http.StatusInternalServerError)
		return
	}
	respond(w, http.StatusCreated, RegisterResponse{
		Success: true,
		Message: "User created successfully",
	})
}

func (h handler) login(w http.ResponseWriter, r *http.Request) {
	req, ok := decode[LoginRequest](w, r)
	if !ok {
		return
	}
	user, err := NewUserSession(req.Username, req.Password, h.store)
	if err != nil {
		log.Printf("[login] logging in %q: %v", req.Username, err)
		http.Error(w, "Wrong credentials", http.StatusUnauthorized)
		return
	}
	respond(w, http.StatusOK, LoginResponse{
		AuthToken:    user.GetAuthToken(),
		RefreshToken: user.GetRefreshToken(),
		Pin:          user.Pin,
		ExpiresIn:    int(GetAuthTokenTTL().Seconds()),
	})
}

func (h handler) changePin(w http.ResponseWriter, r *http.Request) {
	user, ok := AuthCheck(w, r)
	if !ok {
		return
	}
	req, ok := decode[ChangePinRequest](w, r)
	if !ok {
		return
	}
	if req.Pin == "" {
		http.Error(w, "pin required", http.StatusBadRequest)
		return
	}
	if err := ChangeUserPIN(h.store, user.Username, req.Pin); err != nil {
		log.Printf("[login] changing pin: %v", err)
		http.Error(w, "Could not change PIN", http.StatusInternalServerError)
		return
	}
	respond(w, http.StatusOK, req)
}

func (h handler) refreshToken(w http.ResponseWriter, r *http.Request) {
	req, ok := decode[RefreshRequest](w, r)
	if !ok {
		return
	}

	if req.RefreshToken == "" {
		http.Error(w, "refresh_token required", http.StatusBadRequest)
		return
	}

	user, err := RefreshAuthToken(req.Username, req.RefreshToken)
	if err != nil {
		log.Printf("[login] refreshing auth token: %v", err)
		http.Error(w, "Could not generate auth token", http.StatusUnauthorized)
		return
	}

	respond(w, http.StatusOK, RefreshResponse{
		AuthToken: user.GetAuthToken(),
		ExpiresIn: int(GetAuthTokenTTL().Seconds()),
	})
}

func (h handler) isAdmin(r *http.Request) bool {
	token, ok := bearerToken(r)
	return ok && subtle.ConstantTimeCompare([]byte(token), []byte(h.adminToken)) == 1
}

func bearerToken(r *http.Request) (string, bool) {
	token, found := strings.CutPrefix(r.Header.Get("Authorization"), "Bearer ")
	return token, found && token != ""
}

func decode[T any](w http.ResponseWriter, r *http.Request) (T, bool) {
	var request T
	if err := json.NewDecoder(r.Body).Decode(&request); err != nil {
		http.Error(w, "Invalid JSON body", http.StatusBadRequest)
		return request, false
	}
	return request, true
}

func respond(w http.ResponseWriter, status int, body any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	if err := json.NewEncoder(w).Encode(body); err != nil {
		log.Printf("[login] writing response: %v", err)
	}
}
