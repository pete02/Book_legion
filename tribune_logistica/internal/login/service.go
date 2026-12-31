package login

import (
	"crypto/rand"
	"encoding/base64"
	"fmt"
	"sync"
	"time"

	"github.com/alexedwards/argon2id"
	"github.com/book_legion-tribune_logistica/internal/storage"
)

type User struct {
	Username     string
	PasswordHash string
	refreshToken string
	authToken    string
	Pin          string
}

func (u User) GetAuthToken() string {
	return u.authToken
}

func (u User) GetRefreshToken() string {
	return u.refreshToken
}

func NewUser(username string, password string, pin string) (User, error) {
	passwordHash, err := argon2id.CreateHash(password, argon2id.DefaultParams)
	if err != nil {
		return User{}, err
	}

	user := User{
		Username:     username,
		PasswordHash: passwordHash,
		refreshToken: "",
		authToken:    "",
		Pin:          pin,
	}

	return user, nil
}

func verifyPassword(password, hash string) bool {
	match, err := argon2id.ComparePasswordAndHash(password, hash)
	if err != nil {
		return false
	}
	return match
}

func VerifyUserLogin(username, password string, store *storage.SQLStorage) (User, error) {
	user, err := getUser(store, username)
	if err != nil {
		return User{}, err
	}

	if !verifyPassword(password, user.PasswordHash) {
		return User{}, fmt.Errorf("invalid password")
	}

	user.refreshToken = GenerateRandomToken(32)
	user.authToken = GenerateRandomToken(32)
	err = saveRefreshToken(store, user)
	if err != nil {
		return User{}, err
	}
	return user, nil
}

type Session struct {
	user             User
	authExpiresAt    time.Time
	refreshExpiresAt time.Time
}

type SessionStore struct {
	mu             sync.Mutex
	authTtl        time.Duration
	refreshTtl     time.Duration
	byAuthToken    map[string]*Session
	byUser         map[string]string
	byRefreshToken map[string]string
}

func newSessionStore(authTtl time.Duration, refreshTtl time.Duration) *SessionStore {
	return &SessionStore{
		authTtl:        authTtl,
		refreshTtl:     refreshTtl,
		byAuthToken:    make(map[string]*Session),
		byUser:         make(map[string]string),
		byRefreshToken: make(map[string]string),
	}
}

func getSessionByUser(username string) (*Session, error) {
	authToken, exists := sessionStore.byUser[username]
	if !exists {
		return nil, fmt.Errorf("No session")
	}

	session, exists := sessionStore.byAuthToken[authToken]
	if !exists {
		return nil, fmt.Errorf("invalid session")
	}

	return session, nil
}

func getSessionByrefreshToken(refreshToken string) (*Session, error) {
	authToken, exists := sessionStore.byRefreshToken[refreshToken]
	if !exists {
		return nil, fmt.Errorf("invalid refresh token")
	}

	session, exists := sessionStore.byAuthToken[authToken]
	if !exists {
		return nil, fmt.Errorf("invalid session")
	}

	return session, nil
}

var sessionStore = newSessionStore(15*time.Minute, 24*time.Hour)

func GetAuthTokenTTL() time.Duration {
	sessionStore.mu.Lock()
	defer sessionStore.mu.Unlock()
	return sessionStore.authTtl
}

func newSession(user User, sessionStore *SessionStore) User {
	session := Session{
		user:             user,
		authExpiresAt:    time.Now().Add(sessionStore.authTtl),
		refreshExpiresAt: time.Now().Add(sessionStore.refreshTtl),
	}

	sessionStore.mu.Lock()
	defer sessionStore.mu.Unlock()

	existing, err := getSessionByUser(user.Username)
	if err == nil {
		delete(sessionStore.byAuthToken, existing.user.authToken)
		delete(sessionStore.byRefreshToken, existing.user.refreshToken)
		delete(sessionStore.byUser, existing.user.Username)
	}

	sessionStore.byUser[user.Username] = user.authToken
	sessionStore.byAuthToken[user.authToken] = &session
	sessionStore.byRefreshToken[user.refreshToken] = user.authToken

	return user
}

func SetAuthTokenTTL(ttl time.Duration) {
	sessionStore.mu.Lock()
	defer sessionStore.mu.Unlock()
	sessionStore.authTtl = ttl
}

func NewUserSession(username string, password string, store *storage.SQLStorage) (User, error) {
	user, err := VerifyUserLogin(username, password, store)
	if err != nil {
		return User{}, err
	}
	return newSession(user, sessionStore), nil
}

func VerifyUserSession(verifyAuthToken string) (User, error) {
	sessionStore.mu.Lock()
	defer sessionStore.mu.Unlock()
	session, err := sessionStore.byAuthToken[verifyAuthToken]
	if err == false {
		return User{}, fmt.Errorf("invalid session")
	}

	if time.Now().After(session.authExpiresAt) {
		return User{}, fmt.Errorf("auth token expired")
	}

	return session.user, nil
}

func verifyUserrefreshToken(username string, verifyrefreshToken string) (User, error) {
	sessionStore.mu.Lock()
	defer sessionStore.mu.Unlock()
	session, err := getSessionByrefreshToken(verifyrefreshToken)
	if err != nil {
		return User{}, err
	}

	if session.user.Username != username {
		return User{}, fmt.Errorf("Hijacked refresh token")
	}
	if session.user.refreshToken != verifyrefreshToken {
		return User{}, fmt.Errorf("invalid refresh token")
	}
	if time.Now().After(session.refreshExpiresAt) {
		delete(sessionStore.byAuthToken, session.user.authToken)
		delete(sessionStore.byRefreshToken, session.user.refreshToken)
		delete(sessionStore.byUser, session.user.Username)

		return User{}, fmt.Errorf("refresh token expired")

	}

	return session.user, nil
}

func RefreshAuthToken(username string, refreshToken string) (User, error) {
	user, err := verifyUserrefreshToken(username, refreshToken)
	if err != nil {
		return User{}, err
	}
	oldAuthToken := user.authToken

	user.authToken = GenerateRandomToken(32)

	sessionStore.mu.Lock()
	defer sessionStore.mu.Unlock()

	session, err := getSessionByUser(user.Username)
	if err != nil {
		return User{}, err
	}

	session.user = user
	session.authExpiresAt = time.Now().Add(sessionStore.authTtl)

	sessionStore.byAuthToken[user.authToken] = session
	sessionStore.byRefreshToken[user.refreshToken] = user.authToken
	sessionStore.byUser[user.Username] = user.authToken

	delete(sessionStore.byAuthToken, oldAuthToken)

	return user, nil
}

func GenerateRandomToken(length int) string {
	b := make([]byte, length)
	_, _ = rand.Read(b)
	return base64.URLEncoding.EncodeToString(b)
}

func UserHasAccess(user User, pin string, bookID string, store *storage.SQLStorage) (bool, error) {
	userAccess, err := UserNameHasAccess(store, user.Username, bookID)
	if err != nil {
		return false, err
	}
	allAccess, err := AllHaveAccess(store, bookID)
	if err != nil {
		return false, err
	}

	if allAccess {
		return true, nil
	}

	if userAccess {
		return user.Pin == pin, nil
	}

	return false, nil
}
