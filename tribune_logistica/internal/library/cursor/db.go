package cursor

import (
	"database/sql"
	"errors"
	"fmt"

	"github.com/book_legion-tribune_logistica/internal/library/internal"
	"github.com/book_legion-tribune_logistica/internal/storage"
)

// Position of a new cursor.
var startCursor = Cursor{Chapter: 0, Chunk: 0}

// Creates the cursor at the start if it doesn't exist.
func readCursor(store *storage.SQLStorage, bookID, userID string) (Cursor, error) {
	if userID == "" {
		return Cursor{}, internal.ErrNotFound
	}
	_, err := store.DB.Exec(`
		INSERT INTO user_cursors (user_id, book_id, chapter, chunk)
		SELECT ?, b.id, ?, ? FROM books b WHERE b.id = ? AND `+internal.CanModify+`
		ON CONFLICT (user_id, book_id) DO NOTHING`,
		userID, startCursor.Chapter, startCursor.Chunk, bookID, userID)
	if err != nil {
		return Cursor{}, fmt.Errorf("create cursor: %w", err)
	}

	var c Cursor
	err = store.DB.QueryRow(`
		SELECT uc.chapter, uc.chunk
		FROM user_cursors uc JOIN books b ON b.id = uc.book_id
		WHERE uc.user_id = ? AND uc.book_id = ? AND `+internal.CanModify,
		userID, bookID, userID).Scan(&c.Chapter, &c.Chunk)
	if errors.Is(err, sql.ErrNoRows) {
		return Cursor{}, internal.ErrNotFound
	}
	if err != nil {
		return Cursor{}, fmt.Errorf("read cursor: %w", err)
	}
	return c, nil
}

// Creates the cursor if it doesn't exist.
func updateCursor(store *storage.SQLStorage, bookID, userID string, c Cursor) error {
	if userID == "" {
		return internal.ErrNotFound
	}
	res, err := store.DB.Exec(`
		INSERT INTO user_cursors (user_id, book_id, chapter, chunk)
		SELECT ?, b.id, ?, ? FROM books b WHERE b.id = ? AND `+internal.CanModify+`
		ON CONFLICT (user_id, book_id)
		DO UPDATE SET chapter = excluded.chapter, chunk = excluded.chunk`,
		userID, c.Chapter, c.Chunk, bookID, userID)
	if err != nil {
		return fmt.Errorf("update cursor: %w", err)
	}
	return internal.RequireRow(res)
}

func deleteCursor(store *storage.SQLStorage, bookID, userID string) error {
	res, err := store.DB.Exec(`
		DELETE FROM user_cursors
		WHERE user_id = ? AND book_id = ?
		AND EXISTS (SELECT 1 FROM books b WHERE b.id = user_cursors.book_id AND `+internal.CanModify+`)`,
		userID, bookID, userID)
	if err != nil {
		return fmt.Errorf("delete cursor: %w", err)
	}
	return internal.RequireRow(res)
}
