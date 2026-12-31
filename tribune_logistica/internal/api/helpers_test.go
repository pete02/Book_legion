package api

import (
	"testing"

	"github.com/book_legion-tribune_logistica/internal/storage"
)

func NewTestAPI(t *testing.T) *API {
	t.Helper()
	return &API{DB: storage.SetupTestDB(t)}
}
