package library

import (
	"database/sql"
	"errors"
	"fmt"

	"github.com/book_legion-tribune_logistica/internal/storage"
	"github.com/google/uuid"
)

func CreateTables(store *storage.SQLStorage) error {
	_, err := store.DB.Exec(`
		CREATE TABLE IF NOT EXISTS series (
			series_id TEXT PRIMARY KEY,
			series_name TEXT NOT NULL CHECK (series_name <> '')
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
	`)

	return err
}

var ErrNotFound = errors.New("not found")

const bookColumns = `
	b.id, b.title, b.author, b.identifier, b.series_id, b.series_order,
	b.description, b.subject, b.chapter_count, b.profile_version,
	b.opf_path, b.file_path, b.content_hash`

type rowScanner interface {
	Scan(dest ...any) error
}

func scanBook(row rowScanner) (Book, error) {
	var b Book
	err := row.Scan(
		&b.ID, &b.Title, &b.Author, &b.Identifier, &b.SeriesID, &b.SeriesOrder,
		&b.Description, &b.Subject, &b.ChapterCount, &b.ProfileVersion,
		&b.OPFPath, &b.FilePath, &b.ContentHash,
	)
	if errors.Is(err, sql.ErrNoRows) {
		return Book{}, ErrNotFound
	}
	if err != nil {
		return Book{}, fmt.Errorf("scan book: %w", err)
	}
	return b, nil
}

const canModify = `(
	NOT EXISTS (SELECT 1 FROM user_books ub WHERE ub.book_id = b.id)
	OR EXISTS (SELECT 1 FROM user_books ub WHERE ub.book_id = b.id AND ub.user_id = ?)
)`

func readBookAdmin(store *storage.SQLStorage, bookID string) (Book, error) {
	row := store.DB.QueryRow(
		`SELECT `+bookColumns+` FROM books b WHERE b.id = ?`, bookID)
	return scanBook(row)
}

func readBookAnonymous(store *storage.SQLStorage, bookID string) (Book, error) {
	row := store.DB.QueryRow(
		`SELECT `+bookColumns+` FROM books b WHERE b.id = ? AND NOT EXISTS 
		(SELECT 1 FROM user_books ub WHERE ub.book_id = b.id )`, bookID)
	return scanBook(row)
}

func readBookUser(store *storage.SQLStorage, bookID string, userID string) (Book, error) {
	row := store.DB.QueryRow(
		`SELECT `+bookColumns+` FROM books b WHERE b.id = ? AND EXISTS
		(SELECT 1 FROM user_books ub WHERE ub.book_id = b.id AND ub.user_id=? )`, bookID, userID)
	return scanBook(row)
}

// An empty userID inserts a book with no owners (anonymous access).
func insertBook(store *storage.SQLStorage, b Book, seriesName, userID string) error {
	tx, err := store.DB.Begin()
	if err != nil {
		return err
	}
	defer tx.Rollback()

	seriesID, err := ensureSeries(tx, seriesName)
	if err != nil {
		return err
	}

	_, err = tx.Exec(`
		INSERT INTO books (id, title, author, identifier, series_id, series_order,
			description, subject, chapter_count, profile_version,
			opf_path, file_path, content_hash)
		VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
		b.ID, b.Title, b.Author, b.Identifier, seriesID, b.SeriesOrder,
		b.Description, b.Subject, b.ChapterCount, b.ProfileVersion,
		b.OPFPath, b.FilePath, b.ContentHash)
	if err != nil {
		return fmt.Errorf("insert book: %w", err)
	}

	if userID != "" {
		_, err = tx.Exec(`INSERT INTO user_books (user_id, book_id) VALUES (?, ?)`, userID, b.ID)
		if err != nil {
			return fmt.Errorf("grant access: %w", err)
		}
	}
	return tx.Commit()
}

func updateBook(store *storage.SQLStorage, bookID, userID string, u BookUpdate) error {
	tx, err := store.DB.Begin()
	if err != nil {
		return err
	}
	defer tx.Rollback()

	var seriesID *string
	if u.SeriesName != nil {
		if seriesID, err = ensureSeries(tx, *u.SeriesName); err != nil {
			return err
		}
	}

	res, err := tx.Exec(`
		UPDATE books AS b SET
			title        = COALESCE(?, title),
			author       = COALESCE(?, author),
			series_id    = CASE WHEN ? THEN ? ELSE series_id END,
			series_order = COALESCE(?, series_order),
			description  = COALESCE(?, description),
			subject      = COALESCE(?, subject)
		WHERE b.id = ? AND `+canModify,
		u.Title, u.Author, u.SeriesName != nil, seriesID, u.SeriesOrder,
		u.Description, u.Subject, bookID, userID)
	if err != nil {
		return fmt.Errorf("update book: %w", err)
	}
	n, err := res.RowsAffected()
	if err != nil {
		return err
	}
	if n == 0 {
		return ErrNotFound
	}
	return tx.Commit()
}

// Returns the file path so the caller can remove the file.
func deleteBook(store *storage.SQLStorage, bookID, userID string) (string, error) {
	var path string
	err := store.DB.QueryRow(
		`DELETE FROM books AS b WHERE b.id = ? AND `+canModify+`
		RETURNING file_path`,
		bookID, userID).Scan(&path)
	if errors.Is(err, sql.ErrNoRows) {
		return "", ErrNotFound
	}
	return path, err
}

// An empty name means no series (NULL).
func ensureSeries(tx *sql.Tx, name string) (*string, error) {
	if name == "" {
		return nil, nil
	}
	var id string
	err := tx.QueryRow(`
		INSERT INTO series (id, name) VALUES (?, ?)
		ON CONFLICT (name) DO UPDATE SET name = series.name
		RETURNING id`,
		uuid.NewString(), name).Scan(&id)
	if err != nil {
		return nil, fmt.Errorf("ensure series: %w", err)
	}
	return &id, nil
}
