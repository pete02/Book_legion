package book

import (
	"testing"

	"github.com/book_legion-tribune_logistica/internal/library/internal"
	"github.com/book_legion-tribune_logistica/internal/storage"
)

func InsertTestBooks(t *testing.T, store *storage.SQLStorage) {
	t.Helper()
	if err := insertBook(store, TestBook("private"), "Dune", "alice"); err != nil {
		t.Fatal(err)
	}
	if err := insertBook(store, TestBook("public"), "", ""); err != nil {
		t.Fatal(err)
	}
}

func TestBook(id string) Book {
	return Book{ID: id, Title: "Title " + id, OPFPath: "content.opf",
		FilePath: "/books/" + id + ".epub", ContentHash: "hash-" + id}
}

func AddTestBook(t *testing.T, book Book, series, owner string, s *storage.SQLStorage) {
	t.Helper()
	internal.CheckErr(t, insertBook(s, book, series, owner), nil)
}

func ReadTestAdmin(t *testing.T, s *storage.SQLStorage, id string) (Book, error) {
	t.Helper()
	return readBookAdmin(s, id)
}

// NewSeriesFixture adds Dune (alice only), Open (no owners) and
// Mixed (one of each), and returns the series IDs by name.
func NewSeriesFixture(t *testing.T, s *storage.SQLStorage) map[string]string {
	t.Helper()
	InsertTestBooks(t, s) // "private" (Dune) and "public"
	AddTestBook(t, TestBook("open"), "Open", "", s)
	AddTestBook(t, TestBook("mixed-private"), "Mixed", "alice", s)
	AddTestBook(t, TestBook("mixed-public"), "Mixed", "", s)

	ids := map[string]string{"missing": "nope"}
	for id, name := range map[string]string{
		"private": "Dune", "open": "Open", "mixed-public": "Mixed",
	} {
		b, err := ReadTestAdmin(t, s, id)
		internal.CheckErr(t, err, nil)
		ids[name] = *b.SeriesID
	}
	return ids
}
