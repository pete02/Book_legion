package login

import (
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/book_legion-tribune_logistica/internal/storage"
)

func UniqueUsername(t *testing.T) string {
	t.Helper()
	return fmt.Sprintf("%s_%d", strings.ReplaceAll(t.Name(), "/", "_"), time.Now().UnixNano())
}

func LoginAndGetToken(t *testing.T, storage *storage.SQLStorage, username, password string) string {
	t.Helper()
	SeedUser(t, storage, username, password)
	user, err := NewUserSession(username, password, storage)
	if err != nil {
		t.Fatalf("failed to log in seeded user %q: %v", username, err)
	}
	return user.GetAuthToken()
}

func SeedUser(t *testing.T, storage *storage.SQLStorage, username, password string) {
	t.Helper()
	user, err := NewUser(username, password, "0000")
	if err != nil {
		t.Fatalf("failed to build user %q: %v", username, err)
	}
	if err := InsertUser(storage, user); err != nil {
		t.Fatalf("failed to insert user %q: %v", username, err)
	}
}
