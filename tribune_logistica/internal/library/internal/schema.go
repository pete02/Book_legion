package internal

import (
	"database/sql"
	"errors"
	"fmt"

	"github.com/book_legion-tribune_logistica/internal/storage"
)

type RowScanner interface {
	Scan(dest ...any) error
}

const schema = `
CREATE TABLE IF NOT EXISTS series (
	id TEXT PRIMARY KEY,
	name TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (name <> '')
);

CREATE TABLE IF NOT EXISTS books (
	id              TEXT PRIMARY KEY,
	title           TEXT NOT NULL CHECK (title <> ''),
	author          TEXT NOT NULL DEFAULT '',
	identifier      TEXT NOT NULL DEFAULT '',
	series_id       TEXT REFERENCES series(id) ON DELETE SET NULL,
	series_order    REAL,
	description     TEXT NOT NULL DEFAULT '',
	subject         TEXT NOT NULL DEFAULT '',
	chapter_count   INTEGER NOT NULL CHECK (chapter_count >= 0),
	profile_version INTEGER NOT NULL,
	opf_path        TEXT NOT NULL CHECK (opf_path <> ''),
	file_path       TEXT NOT NULL UNIQUE CHECK (file_path <> ''),
	content_hash    TEXT NOT NULL UNIQUE
);

CREATE TABLE IF NOT EXISTS user_books (
	user_id TEXT NOT NULL REFERENCES users(username) ON DELETE CASCADE,
	book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
	PRIMARY KEY (user_id, book_id)
);

CREATE TABLE IF NOT EXISTS user_cursors (
	user_id TEXT NOT NULL REFERENCES users(username) ON DELETE CASCADE,
	book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
	chapter INTEGER NOT NULL,
	chunk   INTEGER NOT NULL,
	PRIMARY KEY (user_id, book_id)
);
`

func CreateTables(store *storage.SQLStorage) error {
	if _, err := store.DB.Exec(schema); err != nil { // schema: your CREATE TABLE statements
		return fmt.Errorf("create tables: %w", err)
	}
	return nil
}

var ErrNotFound = errors.New("not found")

const CanModify = `(
	NOT EXISTS (SELECT 1 FROM user_books ub WHERE ub.book_id = b.id)
	OR EXISTS (SELECT 1 FROM user_books ub WHERE ub.book_id = b.id AND ub.user_id = ?)
)`

func RequireRow(res sql.Result) error {
	n, err := res.RowsAffected()
	if err != nil {
		return err
	}
	if n == 0 {
		return ErrNotFound
	}
	return nil
}
