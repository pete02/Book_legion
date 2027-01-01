package internal

import (
	"errors"
	"testing"

	"github.com/book_legion-tribune_logistica/internal/login"
	"github.com/book_legion-tribune_logistica/internal/storage"
)

func CheckErr(t *testing.T, got, want error) {
	t.Helper()
	if !errors.Is(got, want) {
		t.Fatalf("error = %v, want %v", got, want)
	}
}

// newStore holds "private" (owned by alice) and "public" (no owners).
func NewStore(t *testing.T) *storage.SQLStorage {
	t.Helper()
	store := storage.SetupTestDB(t)
	login.CreateTables(store)
	_, err := store.DB.Exec(`INSERT INTO users (username, password_hash, pin) VALUES ('alice', 'asdads', '1111'), ('bob', 'asdasd', '1111')`)
	if err != nil {
		t.Fatalf("create users: %v", err)
	}
	if err := CreateTables(store); err != nil {
		t.Fatalf("create tables: %v", err)
	}

	store.DB.Exec(`INSERT INTO users VALUES ('alice'), ('bob');`)
	return store
}
