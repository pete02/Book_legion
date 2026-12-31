package login

import (
	"bytes"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"testing"

	"github.com/book_legion-tribune_logistica/internal/storage"
	"github.com/go-chi/chi/v5"
)

const (
	testAdminToken = "test-admin-token"
	testPassword   = "correct horse battery staple"
	testPin        = "0000"
)

type testServer struct {
	router chi.Router
	store  *storage.SQLStorage
}

func newTestServer(t *testing.T) testServer {
	t.Helper()

	t.Setenv("TRIBUNE_LOGISTICA_ADMIN_TOKEN", testAdminToken)

	store := storage.SetupTestDB(t)
	router := chi.NewRouter()

	if err := UseLogin(router, store); err != nil {
		t.Fatalf("failed to configure login routes: %v", err)
	}

	return testServer{router: router, store: store}
}

func (s testServer) post(
	t *testing.T,
	path string,
	authorization string,
	body any,
) *httptest.ResponseRecorder {
	t.Helper()

	encoded, err := json.Marshal(body)
	if err != nil {
		t.Fatalf("failed to marshal request body: %v", err)
	}

	return s.send(http.MethodPost, path, authorization, encoded)
}

func (s testServer) send(
	method string,
	path string,
	authorization string,
	body []byte,
) *httptest.ResponseRecorder {
	request := httptest.NewRequest(
		method,
		path,
		bytes.NewReader(body),
	)

	if authorization != "" {
		request.Header.Set("Authorization", authorization)
	}

	recorder := httptest.NewRecorder()
	s.router.ServeHTTP(recorder, request)

	return recorder
}

func (s testServer) seedUser(t *testing.T) string {
	t.Helper()

	username := UniqueUsername(t)

	user, err := NewUser(username, testPassword, testPin)
	if err != nil {
		t.Fatalf("failed to build user %q: %v", username, err)
	}

	if err := InsertUser(s.store, user); err != nil {
		t.Fatalf("failed to insert user %q: %v", username, err)
	}

	return username
}

func (s testServer) logIn(t *testing.T, username string) LoginResponse {
	t.Helper()

	recorder := s.post(
		t,
		"/login",
		"",
		LoginRequest{
			Username: username,
			Password: testPassword,
		},
	)

	requireStatus(t, recorder, http.StatusOK)

	return decodeBody[LoginResponse](t, recorder)
}

func requireStatus(
	t *testing.T,
	recorder *httptest.ResponseRecorder,
	want int,
) {
	t.Helper()

	if recorder.Code != want {
		t.Fatalf(
			"expected %d, got %d: %s",
			want,
			recorder.Code,
			recorder.Body.String(),
		)
	}
}

func decodeBody[T any](
	t *testing.T,
	recorder *httptest.ResponseRecorder,
) T {
	t.Helper()

	if contentType := recorder.Header().Get("Content-Type"); contentType != "application/json" {
		t.Fatalf(
			"expected Content-Type application/json, got %q",
			contentType,
		)
	}

	var body T

	if err := json.Unmarshal(recorder.Body.Bytes(), &body); err != nil {
		t.Fatalf("failed to decode response body: %v", err)
	}

	return body
}

func bearer(token string) string {
	return "Bearer " + token
}

// -----------------------------------------------------------------------------
// Routes
// -----------------------------------------------------------------------------

func TestRoutes_RejectOtherMethods(t *testing.T) {
	server := newTestServer(t)

	for _, path := range []string{
		"/register",
		"/login",
		"/changepin",
		"/refreshtoken",
	} {
		t.Run(path, func(t *testing.T) {
			requireStatus(
				t,
				server.send(http.MethodGet, path, "", nil),
				http.StatusMethodNotAllowed,
			)
		})
	}
}

func TestRoutes_RejectInvalidJSON(t *testing.T) {
	server := newTestServer(t)
	session := server.logIn(t, server.seedUser(t))

	cases := map[string]string{
		"/register":     bearer(testAdminToken),
		"/login":        "",
		"/changepin":    bearer(session.AuthToken),
		"/refreshtoken": "",
	}

	for path, authorization := range cases {
		t.Run(path, func(t *testing.T) {
			recorder := server.send(
				http.MethodPost,
				path,
				authorization,
				[]byte("{not-valid-json"),
			)

			requireStatus(t, recorder, http.StatusBadRequest)
		})
	}
}

// -----------------------------------------------------------------------------
// Registration
// -----------------------------------------------------------------------------

func TestRegister_RejectsBadAuthorization(t *testing.T) {
	server := newTestServer(t)

	cases := map[string]string{
		"missing header": "",
		"no token":       "Bearer",
		"empty token":    "Bearer ",
		"wrong scheme":   "Basic " + testAdminToken,
		"wrong token":    bearer("wrong-token"),
	}

	for name, authorization := range cases {
		t.Run(name, func(t *testing.T) {
			recorder := server.post(
				t,
				"/register",
				authorization,
				RegisterRequest{"alice", testPassword, testPin},
			)

			requireStatus(t, recorder, http.StatusUnauthorized)
		})
	}
}

func TestRegister_RejectsEveryTokenWhenAdminTokenIsUnset(t *testing.T) {
	t.Setenv("TRIBUNE_LOGISTICA_ADMIN_TOKEN", "")

	router := chi.NewRouter()

	store := storage.SetupTestDB(t)

	if err := UseLogin(router, store); err != nil {
		t.Fatalf("failed to configure login routes: %v", err)
	}

	server := testServer{router: router, store: store}

	recorder := server.post(
		t,
		"/register",
		bearer(testAdminToken),
		RegisterRequest{"alice", testPassword, testPin},
	)

	requireStatus(t, recorder, http.StatusUnauthorized)
}

func TestRegister_RejectsUserToken(t *testing.T) {
	server := newTestServer(t)
	session := server.logIn(t, server.seedUser(t))

	recorder := server.post(
		t,
		"/register",
		bearer(session.AuthToken),
		RegisterRequest{"alice", testPassword, testPin},
	)

	requireStatus(t, recorder, http.StatusUnauthorized)
}

func TestRegister_RejectsMissingFields(t *testing.T) {
	server := newTestServer(t)

	cases := map[string]RegisterRequest{
		"username": {"", testPassword, testPin},
		"password": {"alice", "", testPin},
		"pin":      {"alice", testPassword, ""},
	}

	for name, body := range cases {
		t.Run(name, func(t *testing.T) {
			recorder := server.post(
				t,
				"/register",
				bearer(testAdminToken),
				body,
			)

			requireStatus(t, recorder, http.StatusBadRequest)
		})
	}
}

func TestRegister_CreatesUserWhoCanLogIn(t *testing.T) {
	server := newTestServer(t)
	username := UniqueUsername(t)

	recorder := server.post(
		t,
		"/register",
		bearer(testAdminToken),
		RegisterRequest{username, testPassword, testPin},
	)

	requireStatus(t, recorder, http.StatusCreated)

	if !decodeBody[RegisterResponse](t, recorder).Success {
		t.Error("expected success to be true")
	}

	server.logIn(t, username)
}

// -----------------------------------------------------------------------------
// Login
// -----------------------------------------------------------------------------

func TestLogin_RejectsUnknownUser(t *testing.T) {
	server := newTestServer(t)

	recorder := server.post(
		t,
		"/login",
		"",
		LoginRequest{UniqueUsername(t), testPassword},
	)

	requireStatus(t, recorder, http.StatusUnauthorized)
}

func TestLogin_RejectsWrongPassword(t *testing.T) {
	server := newTestServer(t)

	recorder := server.post(
		t,
		"/login",
		"",
		LoginRequest{server.seedUser(t), "wrong-password"},
	)

	requireStatus(t, recorder, http.StatusUnauthorized)
}

func TestLogin_IssuesValidSession(t *testing.T) {
	server := newTestServer(t)
	username := server.seedUser(t)

	session := server.logIn(t, username)

	if session.AuthToken == "" {
		t.Error("expected an auth token")
	}

	if session.RefreshToken == "" {
		t.Error("expected a refresh token")
	}

	if session.Pin != testPin {
		t.Errorf("expected pin %q, got %q", testPin, session.Pin)
	}

	if want := int(GetAuthTokenTTL().Seconds()); session.ExpiresIn != want {
		t.Errorf("expected expires_in %d, got %d", want, session.ExpiresIn)
	}

	user, err := VerifyUserSession(session.AuthToken)
	if err != nil || user.Username != username {
		t.Errorf(
			"expected a session for %q, got %q, %v",
			username,
			user.Username,
			err,
		)
	}
}

// -----------------------------------------------------------------------------
// Refresh token
// -----------------------------------------------------------------------------

func TestRefreshToken_RejectsMissingToken(t *testing.T) {
	server := newTestServer(t)

	recorder := server.post(
		t,
		"/refreshtoken",
		"",
		RefreshRequest{Username: "alice"},
	)

	requireStatus(t, recorder, http.StatusBadRequest)
}

func TestRefreshToken_RejectsUnknownToken(t *testing.T) {
	server := newTestServer(t)

	recorder := server.post(
		t,
		"/refreshtoken",
		"",
		RefreshRequest{server.seedUser(t), "never-issued"},
	)

	requireStatus(t, recorder, http.StatusUnauthorized)
}

func TestRefreshToken_RejectsAnotherUsersToken(t *testing.T) {
	server := newTestServer(t)

	username := server.seedUser(t)
	session := server.logIn(t, username)

	recorder := server.post(
		t,
		"/refreshtoken",
		"",
		RefreshRequest{"someone-else", session.RefreshToken},
	)

	requireStatus(t, recorder, http.StatusUnauthorized)
}

func TestRefreshToken_ReplacesAuthToken(t *testing.T) {
	server := newTestServer(t)

	username := server.seedUser(t)
	session := server.logIn(t, username)

	recorder := server.post(
		t,
		"/refreshtoken",
		"",
		RefreshRequest{username, session.RefreshToken},
	)

	requireStatus(t, recorder, http.StatusOK)

	refreshed := decodeBody[RefreshResponse](t, recorder)

	if refreshed.AuthToken == "" {
		t.Error("expected a new auth token")
	}

	if want := int(GetAuthTokenTTL().Seconds()); refreshed.ExpiresIn != want {
		t.Errorf("expected expires_in %d, got %d", want, refreshed.ExpiresIn)
	}

	if _, err := VerifyUserSession(session.AuthToken); err == nil {
		t.Error("expected the old auth token to be invalid")
	}

	if _, err := VerifyUserSession(refreshed.AuthToken); err != nil {
		t.Errorf("expected the new auth token to be valid: %v", err)
	}
}

// -----------------------------------------------------------------------------
// Change PIN
// -----------------------------------------------------------------------------

func TestChangePinRoute_RejectsBadAuthorization(t *testing.T) {
	server := newTestServer(t)

	cases := map[string]string{
		"missing":      "",
		"unknown":      bearer("unknown"),
		"wrong scheme": "Basic " + testAdminToken,
		"no token":     "Bearer",
	}

	for name, authorization := range cases {
		t.Run(name, func(t *testing.T) {
			recorder := server.post(
				t,
				"/changepin",
				authorization,
				ChangePinRequest{"1234"},
			)

			requireStatus(t, recorder, http.StatusUnauthorized)
		})
	}
}

func TestChangePinRoute_RejectsEmptyPin(t *testing.T) {
	server := newTestServer(t)
	session := server.logIn(t, server.seedUser(t))

	recorder := server.post(
		t,
		"/changepin",
		bearer(session.AuthToken),
		ChangePinRequest{},
	)

	requireStatus(t, recorder, http.StatusBadRequest)
}

func TestChangePinRoute_StoresNewPin(t *testing.T) {
	server := newTestServer(t)

	username := server.seedUser(t)
	session := server.logIn(t, username)

	recorder := server.post(
		t,
		"/changepin",
		bearer(session.AuthToken),
		ChangePinRequest{"1234"},
	)

	requireStatus(t, recorder, http.StatusOK)

	if pin := server.logIn(t, username).Pin; pin != "1234" {
		t.Errorf("expected pin %q, got %q", "1234", pin)
	}
}
