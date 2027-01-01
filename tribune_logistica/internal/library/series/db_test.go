package series

import (
	"testing"

	"github.com/book_legion-tribune_logistica/internal/library/book"
	"github.com/book_legion-tribune_logistica/internal/library/internal"
	"github.com/book_legion-tribune_logistica/internal/storage"
)

func newSeriesStore(t *testing.T) (*storage.SQLStorage, map[string]string) {
	t.Helper()
	s := internal.NewStore(t)
	return s, book.NewSeriesFixture(t, s)
}

func TestReadSeries(t *testing.T) {
	s, ids := newSeriesStore(t)
	notFound := internal.ErrNotFound
	tests := []struct {
		series           string
		anon, alice, bob error
	}{
		{"Dune", notFound, nil, notFound},
		{"Open", nil, notFound, notFound},
		{"Mixed", nil, nil, notFound},
		{"missing", notFound, notFound, notFound},
	}
	for _, tc := range tests {
		t.Run(tc.series, func(t *testing.T) {
			_, err := readSeriesAnonymous(s, ids[tc.series])
			internal.CheckErr(t, err, tc.anon)
			_, err = readSeriesUser(s, ids[tc.series], "alice")
			internal.CheckErr(t, err, tc.alice)
			_, err = readSeriesUser(s, ids[tc.series], "bob")
			internal.CheckErr(t, err, tc.bob)
		})
	}
}

var seriesModifyCases = []struct {
	series, user string
	want         error
}{
	{"Dune", "alice", nil},
	{"Dune", "bob", internal.ErrNotFound},
	{"Dune", "", internal.ErrNotFound},
	{"Open", "", nil},
	{"Open", "bob", nil},
	{"Mixed", "alice", nil},
	{"Mixed", "bob", internal.ErrNotFound},
	{"Mixed", "", internal.ErrNotFound},
	{"missing", "alice", internal.ErrNotFound},
}

func TestUpdateSeriesName(t *testing.T) {
	for _, tc := range seriesModifyCases {
		t.Run(tc.series+"/"+tc.user, func(t *testing.T) {
			s, ids := newSeriesStore(t)
			internal.CheckErr(t, updateSeries(s, ids[tc.series], tc.user, "New"), tc.want)
			if tc.series == "missing" {
				return
			}
			got, err := readSeriesAdmin(s, ids[tc.series])
			internal.CheckErr(t, err, nil)
			want := tc.series
			if tc.want == nil {
				want = "New"
			}
			if got.Name != want {
				t.Fatalf("name = %q, want %q", got.Name, want)
			}
		})
	}
}

func TestDeleteSeries(t *testing.T) {
	for _, tc := range seriesModifyCases {
		t.Run(tc.series+"/"+tc.user, func(t *testing.T) {
			s, ids := newSeriesStore(t)
			internal.CheckErr(t, deleteSeries(s, ids[tc.series], tc.user), tc.want)
			if tc.series == "missing" {
				return
			}
			_, err := readSeriesAdmin(s, ids[tc.series])
			want := error(nil)
			if tc.want == nil {
				want = internal.ErrNotFound
			}
			internal.CheckErr(t, err, want)
		})
	}
}

func TestDeleteSeriesKeepsBooks(t *testing.T) {
	s, ids := newSeriesStore(t)
	internal.CheckErr(t, deleteSeries(s, ids["Mixed"], "alice"), nil)
	for _, id := range []string{"mixed-private", "mixed-public"} {
		b, err := book.ReadTestAdmin(t, s, id)
		internal.CheckErr(t, err, nil)
		if b.SeriesID != nil {
			t.Fatalf("%s still has series %q", id, *b.SeriesID)
		}
	}
}
