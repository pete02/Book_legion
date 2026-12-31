package api

import (
	"testing"

	"github.com/book_legion-tribune_logistica/internal/login"
	"github.com/book_legion-tribune_logistica/internal/storage"
)

func NewTestAPI(t *testing.T) *API {
	t.Helper()
	return &API{DB: storage.SetupTestDB(t)}
}

func SeedUser(t *testing.T, a *API, username, password string) {
	t.Helper()
	user, err := login.NewUser(username, password, "0000")
	if err != nil {
		t.Fatalf("failed to build user %q: %v", username, err)
	}
	if err := login.InsertUser(a.DB, user); err != nil {
		t.Fatalf("failed to insert user %q: %v", username, err)
	}
}

func LoginAndGetToken(t *testing.T, a *API, username, password string) string {
	t.Helper()
	SeedUser(t, a, username, password)
	user, err := login.NewUserSession(username, password, a.DB)
	if err != nil {
		t.Fatalf("failed to log in seeded user %q: %v", username, err)
	}
	return user.GetAuthToken()
}
