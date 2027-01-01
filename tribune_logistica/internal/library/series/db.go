package series

import (
	"database/sql"
	"errors"
	"fmt"

	"github.com/book_legion-tribune_logistica/internal/library/internal"
	"github.com/book_legion-tribune_logistica/internal/storage"
)

func scanSeries(row internal.RowScanner) (Series, error) {
	var s Series
	err := row.Scan(&s.ID, &s.Name)
	if errors.Is(err, sql.ErrNoRows) {
		return Series{}, internal.ErrNotFound
	}
	if err != nil {
		return Series{}, fmt.Errorf("scan series: %w", err)
	}
	return s, nil
}

const selectSeries = `SELECT s.id, s.name FROM series s WHERE s.id = ?`

func readSeriesAdmin(store *storage.SQLStorage, seriesID string) (Series, error) {
	return scanSeries(store.DB.QueryRow(selectSeries, seriesID))
}

func readSeriesAnonymous(store *storage.SQLStorage, seriesID string) (Series, error) {
	return scanSeries(store.DB.QueryRow(selectSeries+`
		AND EXISTS (SELECT 1 FROM books b WHERE b.series_id = s.id
			AND NOT EXISTS (SELECT 1 FROM user_books ub WHERE ub.book_id = b.id))`,
		seriesID))
}

func readSeriesUser(store *storage.SQLStorage, seriesID, userID string) (Series, error) {
	return scanSeries(store.DB.QueryRow(selectSeries+`
		AND EXISTS (SELECT 1 FROM books b
			JOIN user_books ub ON ub.book_id = b.id
			WHERE b.series_id = s.id AND ub.user_id = ?)`,
		seriesID, userID))
}

// No book in the series is off limits. Takes one argument: userID.
const canModifySeries = `NOT EXISTS (
	SELECT 1 FROM books b WHERE b.series_id = s.id AND NOT ` + internal.CanModify + `)`

func updateSeries(store *storage.SQLStorage, seriesID, userID, name string) error {
	res, err := store.DB.Exec(
		`UPDATE series AS s SET name = ? WHERE s.id = ? AND `+canModifySeries,
		name, seriesID, userID)
	if err != nil {
		return fmt.Errorf("update series: %w", err)
	}
	return internal.RequireRow(res)
}

// Books are kept; their series_id becomes NULL.
func deleteSeries(store *storage.SQLStorage, seriesID, userID string) error {
	res, err := store.DB.Exec(
		`DELETE FROM series AS s WHERE s.id = ? AND `+canModifySeries,
		seriesID, userID)
	if err != nil {
		return fmt.Errorf("delete series: %w", err)
	}
	return internal.RequireRow(res)
}
