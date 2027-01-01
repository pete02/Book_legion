package storage

import (
	"database/sql"
	"encoding/json"
	"net/http/httptest"
	"testing"

	_ "modernc.org/sqlite"
)

func SetupTestDB(t *testing.T) *SQLStorage {
	t.Helper()

	db, err := sql.Open("sqlite", "file::memory:?_pragma=foreign_keys(1)")
	if err != nil {
		t.Fatalf("failed to open test database: %v", err)
	}
	db.SetMaxOpenConns(1)

	store, err := NewSQLStorage(db)
	if err != nil {
		db.Close()
		t.Fatalf("failed to create SQL storage: %v", err)
	}
	t.Cleanup(func() {
		db.Close()
	})
	return store
}

func DecodeJSON(t *testing.T, rr *httptest.ResponseRecorder, v interface{}) {
	t.Helper()
	if err := json.NewDecoder(rr.Body).Decode(v); err != nil {
		t.Fatalf("failed to decode response body %q: %v", rr.Body.String(), err)
	}
}
