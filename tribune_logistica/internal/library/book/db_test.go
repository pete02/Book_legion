package book

import (
	"testing"

	"github.com/book_legion-tribune_logistica/internal/library/internal"
	"github.com/book_legion-tribune_logistica/internal/storage"
)

// newStore holds "private" (owned by alice) and "public" (no owners).
func newStore(t *testing.T) *storage.SQLStorage {
	t.Helper()
	store := internal.NewStore(t)
	InsertTestBooks(t, store)
	return store
}

func TestReadAccess(t *testing.T) {
	s := newStore(t)
	tests := []struct {
		name string
		read func() (Book, error)
		want error
	}{
		{"admin private", func() (Book, error) { return readBookAdmin(s, "private") }, nil},
		{"admin public", func() (Book, error) { return readBookAdmin(s, "public") }, nil},
		{"anon private", func() (Book, error) { return readBookAnonymous(s, "private") }, internal.ErrNotFound},
		{"anon public", func() (Book, error) { return readBookAnonymous(s, "public") }, nil},
		{"owner", func() (Book, error) { return readBookUser(s, "private", "alice") }, nil},
		{"non-owner", func() (Book, error) { return readBookUser(s, "private", "bob") }, internal.ErrNotFound},
		{"user public", func() (Book, error) { return readBookUser(s, "public", "alice") }, internal.ErrNotFound},
		{"missing", func() (Book, error) { return readBookAdmin(s, "nope") }, internal.ErrNotFound},
	}
	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			_, err := tc.read()
			internal.CheckErr(t, err, tc.want)
		})
	}
}

var modifyCases = []struct {
	name, book, user string
	want             error
}{
	{"owner", "private", "alice", nil},
	{"non-owner", "private", "bob", internal.ErrNotFound},
	{"anon private", "private", "", internal.ErrNotFound},
	{"anon public", "public", "", nil},
	{"user public", "public", "bob", nil},
	{"missing", "nope", "alice", internal.ErrNotFound},
}

func TestUpdateBook(t *testing.T) {
	for _, tc := range modifyCases {
		t.Run(tc.name, func(t *testing.T) {
			s := newStore(t)
			title := "New"
			internal.CheckErr(t, updateBook(s, tc.book, tc.user, BookUpdate{Title: &title}), tc.want)

			if tc.book == "nope" {
				return
			}
			b, err := readBookAdmin(s, tc.book)
			internal.CheckErr(t, err, nil)
			if changed := b.Title == title; changed != (tc.want == nil) {
				t.Fatalf("title = %q", b.Title)
			}
		})
	}
}

func TestUpdateSeries(t *testing.T) {
	s := newStore(t)
	none := ""
	internal.CheckErr(t, updateBook(s, "private", "alice", BookUpdate{SeriesName: &none}), nil)
	b, err := readBookAdmin(s, "private")
	internal.CheckErr(t, err, nil)
	if b.SeriesID != nil {
		t.Fatalf("series = %q, want nil", *b.SeriesID)
	}
}

func TestDeleteBook(t *testing.T) {
	for _, tc := range modifyCases {
		t.Run(tc.name, func(t *testing.T) {
			s := newStore(t)
			path, err := deleteBook(s, tc.book, tc.user)
			internal.CheckErr(t, err, tc.want)

			if tc.want == nil {
				if path != TestBook(tc.book).FilePath {
					t.Fatalf("path = %q", path)
				}
				_, err = readBookAdmin(s, tc.book)
				internal.CheckErr(t, err, internal.ErrNotFound)
			} else if tc.book != "nope" {
				_, err = readBookAdmin(s, tc.book)
				internal.CheckErr(t, err, nil)
			}
		})
	}
}

func TestReinsertFails(t *testing.T) {
	s := newStore(t)
	if err := insertBook(s, TestBook("private"), "Other", "bob"); err == nil {
		t.Fatal("expected duplicate error")
	}
	_, err := readBookUser(s, "private", "bob")
	internal.CheckErr(t, err, internal.ErrNotFound)

	var n int
	internal.CheckErr(t, s.DB.QueryRow(`SELECT COUNT(*) FROM series`).Scan(&n), nil)
	if n != 1 {
		t.Fatalf("series count = %d, want 1", n)
	}
}
