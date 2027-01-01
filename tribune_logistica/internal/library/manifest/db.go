package manifest

import (
	"fmt"

	"github.com/book_legion-tribune_logistica/internal/storage"
)

func readManifestAdmin(store *storage.SQLStorage) (Manifest, error) {
	return queryManifest(store, `1 = 1`)
}

func readManifestAnonymous(store *storage.SQLStorage) (Manifest, error) {
	return queryManifest(store,
		`NOT EXISTS (SELECT 1 FROM user_books ub WHERE ub.book_id = b.id)`)
}

func readManifestUser(store *storage.SQLStorage, userID string) (Manifest, error) {
	return queryManifest(store,
		`EXISTS (SELECT 1 FROM user_books ub WHERE ub.book_id = b.id AND ub.user_id = ?)`,
		userID)
}

// filter must be a constant from this package, never user input.
func queryManifest(store *storage.SQLStorage, filter string, args ...any) (Manifest, error) {
	m := Manifest{Series: []ManifestEntry{}}

	rows, err := store.DB.Query(`
		WITH ranked AS (
			SELECT s.id, s.name, b.id AS book_id,
				ROW_NUMBER() OVER (
					PARTITION BY s.id
					ORDER BY b.series_order IS NULL, b.series_order, b.title, b.id
				) AS rn
			FROM series s
			JOIN books b ON b.series_id = s.id
			WHERE `+filter+`
		)
		SELECT id, name, book_id FROM ranked WHERE rn = 1 ORDER BY name, id`,
		args...)
	if err != nil {
		return m, fmt.Errorf("query manifest: %w", err)
	}
	defer rows.Close()

	for rows.Next() {
		var e ManifestEntry
		if err := rows.Scan(&e.SeriesID, &e.SeriesName, &e.FirstBookID); err != nil {
			return m, fmt.Errorf("scan manifest: %w", err)
		}
		m.Series = append(m.Series, e)
	}
	if err := rows.Err(); err != nil {
		return m, fmt.Errorf("iterate manifest: %w", err)
	}
	return m, nil
}
