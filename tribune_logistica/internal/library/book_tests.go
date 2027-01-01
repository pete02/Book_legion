package library

import (
	"errors"
	"testing"

	"github.com/book_legion-tribune_logistica/internal/storage"
	_ "modernc.org/sqlite"
)

const testSchema = `
CREATE TABLE users (username TEXT PRIMARY KEY);
CREATE TABLE series (
	id TEXT PRIMARY KEY,
	name TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (name <> ''));
CREATE TABLE books (
	id TEXT PRIMARY KEY,
	title TEXT NOT NULL CHECK (title <> ''),
	author TEXT NOT NULL DEFAULT '',
	identifier TEXT NOT NULL DEFAULT '',
	series_id TEXT REFERENCES series(id) ON DELETE SET NULL,
	series_order REAL,
	description TEXT NOT NULL DEFAULT '',
	subject TEXT NOT NULL DEFAULT '',
	chapter_count INTEGER NOT NULL CHECK (chapter_count >= 0),
	profile_version INTEGER NOT NULL,
	opf_path TEXT NOT NULL CHECK (opf_path <> ''),
	file_path TEXT NOT NULL UNIQUE CHECK (file_path <> ''),
	content_hash TEXT NOT NULL UNIQUE);
CREATE TABLE user_books (
	user_id TEXT NOT NULL REFERENCES users(username) ON DELETE CASCADE,
	book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
	PRIMARY KEY (user_id, book_id));
INSERT INTO users VALUES ('alice'), ('bob');
`

func testBook(id string) Book {
	return Book{ID: id, Title: "Title " + id, OPFPath: "content.opf",
		FilePath: "/books/" + id + ".epub", ContentHash: "hash-" + id}
}

// newStore holds "private" (owned by alice) and "public" (no owners).
func newStore(t *testing.T) *storage.SQLStorage {
	t.Helper()
	store := storage.SetupTestDB(t)
	CreateTables(store)
	if err := insertBook(store, testBook("private"), "Dune", "alice"); err != nil {
		t.Fatal(err)
	}
	if err := insertBook(store, testBook("public"), "", ""); err != nil {
		t.Fatal(err)
	}
	return store
}

func checkErr(t *testing.T, got, want error) {
	t.Helper()
	if !errors.Is(got, want) {
		t.Fatalf("error = %v, want %v", got, want)
	}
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
		{"anon private", func() (Book, error) { return readBookAnonymous(s, "private") }, ErrNotFound},
		{"anon public", func() (Book, error) { return readBookAnonymous(s, "public") }, nil},
		{"owner", func() (Book, error) { return readBookUser(s, "private", "alice") }, nil},
		{"non-owner", func() (Book, error) { return readBookUser(s, "private", "bob") }, ErrNotFound},
		{"user public", func() (Book, error) { return readBookUser(s, "public", "alice") }, ErrNotFound},
		{"missing", func() (Book, error) { return readBookAdmin(s, "nope") }, ErrNotFound},
	}
	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			_, err := tc.read()
			checkErr(t, err, tc.want)
		})
	}
}

var modifyCases = []struct {
	name, book, user string
	want             error
}{
	{"owner", "private", "alice", nil},
	{"non-owner", "private", "bob", ErrNotFound},
	{"anon private", "private", "", ErrNotFound},
	{"anon public", "public", "", nil},
	{"user public", "public", "bob", nil},
	{"missing", "nope", "alice", ErrNotFound},
}

func TestUpdateBook(t *testing.T) {
	for _, tc := range modifyCases {
		t.Run(tc.name, func(t *testing.T) {
			s := newStore(t)
			title := "New"
			checkErr(t, updateBook(s, tc.book, tc.user, BookUpdate{Title: &title}), tc.want)

			if tc.book == "nope" {
				return
			}
			b, err := readBookAdmin(s, tc.book)
			checkErr(t, err, nil)
			if changed := b.Title == title; changed != (tc.want == nil) {
				t.Fatalf("title = %q", b.Title)
			}
		})
	}
}

func TestUpdateSeries(t *testing.T) {
	s := newStore(t)
	none := ""
	checkErr(t, updateBook(s, "private", "alice", BookUpdate{SeriesName: &none}), nil)
	b, err := readBookAdmin(s, "private")
	checkErr(t, err, nil)
	if b.SeriesID != nil {
		t.Fatalf("series = %q, want nil", *b.SeriesID)
	}
}

func TestDeleteBook(t *testing.T) {
	for _, tc := range modifyCases {
		t.Run(tc.name, func(t *testing.T) {
			s := newStore(t)
			path, err := deleteBook(s, tc.book, tc.user)
			checkErr(t, err, tc.want)

			if tc.want == nil {
				if path != testBook(tc.book).FilePath {
					t.Fatalf("path = %q", path)
				}
				_, err = readBookAdmin(s, tc.book)
				checkErr(t, err, ErrNotFound)
			} else if tc.book != "nope" {
				_, err = readBookAdmin(s, tc.book)
				checkErr(t, err, nil)
			}
		})
	}
}

func TestReinsertFails(t *testing.T) {
	s := newStore(t)
	if err := insertBook(s, testBook("private"), "Other", "bob"); err == nil {
		t.Fatal("expected duplicate error")
	}
	_, err := readBookUser(s, "private", "bob")
	checkErr(t, err, ErrNotFound)

	var n int
	checkErr(t, s.DB.QueryRow(`SELECT COUNT(*) FROM series`).Scan(&n), nil)
	if n != 1 {
		t.Fatalf("series count = %d, want 1", n)
	}
}
