package manifest

type ManifestEntry struct {
	SeriesID    string `json:"series_id"`
	SeriesName  string `json:"series_name"`
	FirstBookID string `json:"first_book_id"`
}

type Manifest struct {
	Series []ManifestEntry `json:"series"`
}
