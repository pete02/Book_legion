package library

type Series struct {
	ID   string `json:"series_id"`
	Name string `json:"series_name"`
}

type Book struct {
	ID             string   `json:"id"`
	Title          string   `json:"title"`
	Author         string   `json:"author"`
	Identifier     string   `json:"identifier"`
	SeriesID       *string  `json:"series_id"`    // nil: standalone
	SeriesOrder    *float64 `json:"series_order"` // nil: unnumbered
	Description    string   `json:"description"`
	Subject        string   `json:"subject"`
	ChapterCount   int      `json:"chapter_count"`
	ProfileVersion int64    `json:"profile_version"`

	// Internal, never sent to clients
	OPFPath     string `json:"-"`
	FilePath    string `json:"-"`
	ContentHash string `json:"-"`
}

// BookUpdate holds the editable fields; nil means unchanged.
type BookUpdate struct {
	Title       *string  `json:"title"`
	Author      *string  `json:"author"`
	SeriesName  *string  `json:"series_name"` // "" removes from series
	SeriesOrder *float64 `json:"series_order"`
	Description *string  `json:"description"`
	Subject     *string  `json:"subject"`
}

type ManifestEntry struct {
	SeriesID    string `json:"series_id"`
	SeriesName  string `json:"series_name"`
	FirstBookID string `json:"first_book_id"`
}

type Manifest struct {
	Series []ManifestEntry `json:"series"`
}
