package api

import (
	"testing"

	"github.com/book_legion-tribune_logistica/internal/login"
	"github.com/book_legion-tribune_logistica/internal/storage"
)

func NewTestAPI(t *testing.T) *API {
	t.Helper()
	store := storage.SetupTestDB(t)
	login.CreateTables(store)

	return &API{DB: store}
}
