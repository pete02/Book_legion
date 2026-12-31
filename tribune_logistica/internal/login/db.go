package login

import (
	"database/sql"
	"errors"
	"fmt"

	"github.com/book_legion-tribune_logistica/internal/storage"
)

func createTables(store *storage.SQLStorage) error {
	_, err := store.DB.Exec(`
		CREATE TABLE IF NOT EXISTS users (
			username TEXT NOT NULL PRIMARY KEY CHECK (username <> ''),
			password_hash TEXT NOT NULL CHECK (password_hash <> ''),
			pin TEXT NOT NULL CHECK (pin <> ''),
			refresh_token TEXT
		);

		CREATE TABLE IF NOT EXISTS user_access (
			book_id TEXT NOT NULL,
			user_id TEXT NOT NULL,
			PRIMARY KEY (book_id, user_id),
			FOREIGN KEY (book_id) REFERENCES books(id),
			FOREIGN KEY (user_id) REFERENCES users(username)
		);
	`)
	return err
}

func InsertUser(store *storage.SQLStorage, user User) error {
	err := createTables(store)
	if err != nil {
		return err
	}
	_, err = store.DB.Exec(`
		INSERT INTO users (username, password_hash, pin, refresh_token)
		VALUES (?, ?, ?, ?)
	`, user.Username, user.PasswordHash, user.Pin, user.refreshToken)
	return err
}

func saveRefreshToken(store *storage.SQLStorage, user User) error {
	_, err := store.DB.Exec(`
		UPDATE users
		SET refresh_token = ?
		WHERE username = ?
	`, user.refreshToken, user.Username)
	return err
}

func getUser(store *storage.SQLStorage, username string) (User, error) {
	user := User{Username: username}
	var refreshToken sql.NullString

	err := store.DB.QueryRow(`
		SELECT password_hash, pin, refresh_token
		FROM users
		WHERE username = ?
	`, username).Scan(&user.PasswordHash, &user.Pin, &refreshToken)
	if errors.Is(err, sql.ErrNoRows) {
		return User{}, fmt.Errorf("user not found")
	}
	if err != nil {
		return User{}, err
	}

	user.refreshToken = refreshToken.String
	return user, nil
}

func ChangeUserPIN(store *storage.SQLStorage, username, pin string) error {
	_, err := store.DB.Exec(`
		UPDATE users
		SET pin = ?
		WHERE username = ?
	`, pin, username)
	return err
}

func InsertUserAccess(store *storage.SQLStorage, user User, bookID string) error {
	_, err := store.DB.Exec(`
		INSERT INTO user_access (book_id, user_id)
		VALUES (?, ?)
	`, bookID, user.Username)
	return err
}

func AllHaveAccess(store *storage.SQLStorage, bookID string) (bool, error) {
	var hasAccess bool

	err := store.DB.QueryRow(`
		NOT EXISTS (
			SELECT 1
			FROM user_access
			WHERE book_id = ?
		)
	`, bookID).Scan(&hasAccess)

	return hasAccess, err
}

func UserNameHasAccess(store *storage.SQLStorage, userName, bookID string) (bool, error) {
	var hasAccess bool

	err := store.DB.QueryRow(`
		EXISTS (
			SELECT 1
			FROM user_access
			WHERE book_id = ?
				AND user_id = ?
		)
	`, bookID, bookID, userName).Scan(&hasAccess)

	return hasAccess, err
}
