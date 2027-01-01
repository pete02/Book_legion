package library

import (
	"errors"
	"reflect"
	"testing"

	"github.com/book_legion-tribune_logistica/internal/login"
	"github.com/book_legion-tribune_logistica/internal/storage"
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
`

func testBook(id string) Book {
	return Book{ID: id, Title: "Title " + id, OPFPath: "content.opf",
		FilePath: "/books/" + id + ".epub", ContentHash: "hash-" + id}
}

// newStore holds "private" (owned by alice) and "public" (no owners).
func newStore(t *testing.T) *storage.SQLStorage {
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

// newSeriesStore returns series IDs by name:
// Dune (alice only), Open (no owners), Mixed (one of each).
func newSeriesStore(t *testing.T) (*storage.SQLStorage, map[string]string) {
	t.Helper()
	s := newStore(t)
	add := func(id, series, owner string) {
		checkErr(t, insertBook(s, testBook(id), series, owner), nil)
	}
	add("open", "Open", "")
	add("mixed-private", "Mixed", "alice")
	add("mixed-public", "Mixed", "")

	ids := map[string]string{"missing": "nope"}
	for book, series := range map[string]string{
		"private": "Dune", "open": "Open", "mixed-public": "Mixed",
	} {
		b, err := readBookAdmin(s, book)
		checkErr(t, err, nil)
		ids[series] = *b.SeriesID
	}
	return s, ids
}

func TestReadSeries(t *testing.T) {
	s, ids := newSeriesStore(t)
	tests := []struct {
		series           string
		anon, alice, bob error
	}{
		{"Dune", ErrNotFound, nil, ErrNotFound},
		{"Open", nil, ErrNotFound, ErrNotFound},
		{"Mixed", nil, nil, ErrNotFound},
		{"missing", ErrNotFound, ErrNotFound, ErrNotFound},
	}
	for _, tc := range tests {
		t.Run(tc.series, func(t *testing.T) {
			_, err := readSeriesAnonymous(s, ids[tc.series])
			checkErr(t, err, tc.anon)
			_, err = readSeriesUser(s, ids[tc.series], "alice")
			checkErr(t, err, tc.alice)
			_, err = readSeriesUser(s, ids[tc.series], "bob")
			checkErr(t, err, tc.bob)
		})
	}
}

var seriesModifyCases = []struct {
	series, user string
	want         error
}{
	{"Dune", "alice", nil},
	{"Dune", "bob", ErrNotFound},
	{"Dune", "", ErrNotFound},
	{"Open", "", nil},
	{"Open", "bob", nil},
	{"Mixed", "alice", nil},
	{"Mixed", "bob", ErrNotFound},
	{"Mixed", "", ErrNotFound},
	{"missing", "alice", ErrNotFound},
}

func TestUpdateSeriesName(t *testing.T) {
	for _, tc := range seriesModifyCases {
		t.Run(tc.series+"/"+tc.user, func(t *testing.T) {
			s, ids := newSeriesStore(t)
			checkErr(t, updateSeries(s, ids[tc.series], tc.user, "New"), tc.want)
			if tc.series == "missing" {
				return
			}
			got, err := readSeriesAdmin(s, ids[tc.series])
			checkErr(t, err, nil)
			want := tc.series
			if tc.want == nil {
				want = "New"
			}
			if got.Name != want {
				t.Fatalf("name = %q, want %q", got.Name, want)
			}
		})
	}
}

func TestDeleteSeries(t *testing.T) {
	for _, tc := range seriesModifyCases {
		t.Run(tc.series+"/"+tc.user, func(t *testing.T) {
			s, ids := newSeriesStore(t)
			checkErr(t, deleteSeries(s, ids[tc.series], tc.user), tc.want)
			if tc.series == "missing" {
				return
			}
			_, err := readSeriesAdmin(s, ids[tc.series])
			if tc.want == nil {
				checkErr(t, err, ErrNotFound)
			} else {
				checkErr(t, err, nil)
			}
		})
	}
}

func TestDeleteSeriesKeepsBooks(t *testing.T) {
	s, ids := newSeriesStore(t)
	checkErr(t, deleteSeries(s, ids["Mixed"], "alice"), nil)
	for _, id := range []string{"mixed-private", "mixed-public"} {
		b, err := readBookAdmin(s, id)
		checkErr(t, err, nil)
		if b.SeriesID != nil {
			t.Fatalf("%s still has series %q", id, *b.SeriesID)
		}
	}
}

func TestReadManifest(t *testing.T) {
	s, ids := newSeriesStore(t)
	entry := func(series, book string) ManifestEntry {
		return ManifestEntry{SeriesID: ids[series], SeriesName: series, FirstBookID: book}
	}

	tests := []struct {
		name string
		read func() (Manifest, error)
		want []ManifestEntry
	}{
		{"admin", func() (Manifest, error) { return readManifestAdmin(s) },
			[]ManifestEntry{entry("Dune", "private"), entry("Mixed", "mixed-private"), entry("Open", "open")}},
		{"anonymous", func() (Manifest, error) { return readManifestAnonymous(s) },
			[]ManifestEntry{entry("Mixed", "mixed-public"), entry("Open", "open")}},
		{"alice", func() (Manifest, error) { return readManifestUser(s, "alice") },
			[]ManifestEntry{entry("Dune", "private"), entry("Mixed", "mixed-private")}},
		{"bob", func() (Manifest, error) { return readManifestUser(s, "bob") },
			[]ManifestEntry{}},
	}
	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			got, err := tc.read()
			checkErr(t, err, nil)
			if !reflect.DeepEqual(got.Series, tc.want) {
				t.Fatalf("got %+v, want %+v", got.Series, tc.want)
			}
		})
	}
}

func TestManifestSeriesOrder(t *testing.T) {
	s := newStore(t)
	add := func(id string, order *float64) {
		b := testBook(id)
		b.SeriesOrder = order
		checkErr(t, insertBook(s, b, "Ordered", ""), nil)
	}
	one, two := 1.0, 2.0
	add("a-unnumbered", nil)
	add("b-second", &two)
	add("c-first", &one)

	m, err := readManifestAnonymous(s)
	checkErr(t, err, nil)
	if len(m.Series) != 1 || m.Series[0].FirstBookID != "c-first" {
		t.Fatalf("got %+v, want first book c-first", m.Series)
	}
}
