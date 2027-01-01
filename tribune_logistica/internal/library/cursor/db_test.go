package cursor

import (
	"testing"

	"github.com/book_legion-tribune_logistica/internal/library/book"
	"github.com/book_legion-tribune_logistica/internal/library/internal"
	"github.com/book_legion-tribune_logistica/internal/storage"
)

func newStore(t *testing.T) *storage.SQLStorage {
	store := internal.NewStore(t)
	book.InsertTestBooks(t, store)
	return store
}

func TestCursorLifecycle(t *testing.T) {
	for _, tc := range []struct{ book, user string }{
		{"private", "alice"},
		{"public", "bob"},
	} {
		t.Run(tc.book, func(t *testing.T) {
			s := newStore(t)
			expect := func(want Cursor) {
				t.Helper()
				got, err := readCursor(s, tc.book, tc.user)
				internal.CheckErr(t, err, nil)
				if got != want {
					t.Fatalf("cursor = %+v, want %+v", got, want)
				}
			}

			expect(startCursor) // created by read
			for _, c := range []Cursor{{2, 3}, {4, 5}} {
				internal.CheckErr(t, updateCursor(s, tc.book, tc.user, c), nil)
				expect(c)
			}
			internal.CheckErr(t, deleteCursor(s, tc.book, tc.user), nil)
			internal.CheckErr(t, deleteCursor(s, tc.book, tc.user), internal.ErrNotFound)

			internal.CheckErr(t, updateCursor(s, tc.book, tc.user, Cursor{1, 1}), nil) // created by update
			expect(Cursor{1, 1})
		})
	}
}

func TestCursorDenied(t *testing.T) {
	for _, tc := range []struct{ name, book, user string }{
		{"non-owner", "private", "bob"},
		{"anonymous", "public", ""},
		{"missing book", "nope", "alice"},
	} {
		t.Run(tc.name, func(t *testing.T) {
			s := newStore(t)
			_, err := readCursor(s, tc.book, tc.user)
			internal.CheckErr(t, err, internal.ErrNotFound)
			internal.CheckErr(t, updateCursor(s, tc.book, tc.user, Cursor{1, 1}), internal.ErrNotFound)
			internal.CheckErr(t, deleteCursor(s, tc.book, tc.user), internal.ErrNotFound)
		})
	}
}
