package login

import (
	"fmt"
	"strings"
	"testing"
	"time"
)

func UniqueUsername(t *testing.T) string {
	t.Helper()
	return fmt.Sprintf("%s_%d", strings.ReplaceAll(t.Name(), "/", "_"), time.Now().UnixNano())
}
