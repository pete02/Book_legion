package manifest

import (
	"reflect"
	"testing"

	"github.com/book_legion-tribune_logistica/internal/library/book"
	"github.com/book_legion-tribune_logistica/internal/library/internal"
)

func TestReadManifest(t *testing.T) {
	s := internal.NewStore(t)
	ids := book.NewSeriesFixture(t, s)
	entry := func(series, bookID string) ManifestEntry {
		return ManifestEntry{SeriesID: ids[series], SeriesName: series, FirstBookID: bookID}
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
			internal.CheckErr(t, err, nil)
			if !reflect.DeepEqual(got.Series, tc.want) {
				t.Fatalf("got %+v, want %+v", got.Series, tc.want)
			}
		})
	}
}

func TestManifestSeriesOrder(t *testing.T) {
	s := internal.NewStore(t)
	add := func(id string, order *float64) {
		b := book.TestBook(id)
		b.SeriesOrder = order
		book.AddTestBook(t, b, "Ordered", "", s)
	}
	one, two := 1.0, 2.0
	add("a-unnumbered", nil)
	add("b-second", &two)
	add("c-first", &one)

	m, err := readManifestAnonymous(s)
	internal.CheckErr(t, err, nil)
	if len(m.Series) != 1 || m.Series[0].FirstBookID != "c-first" {
		t.Fatalf("got %+v, want first book c-first", m.Series)
	}
}
