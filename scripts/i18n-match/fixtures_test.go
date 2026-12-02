// Regenerate MyGO's high-confidence projection of the upstream language-matcher cases.
// The two x/text fixture files already use BCP 47. MyGO's POSIX cases live in the Rust test.
package language

import (
	"bufio"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func fixtureTags(s string) ([]string, []Tag, []string) {
	fields := strings.Fields(strings.ReplaceAll(s, ",", " "))
	var tags []Tag
	var spellings []string
	for _, field := range fields {
		if tag, err := Parse(field); err == nil && tag != Und {
			tags = append(tags, tag)
			spellings = append(spellings, field)
		}
	}
	return fields, tags, spellings
}

func TestExportPlicoFixtures(t *testing.T) {
	output := filepath.Join(filepath.Dir(os.Getenv("PLICO_MATCH_TABLE")), "../tests/fixtures/language-match.txt")
	out, err := os.Create(output)
	if err != nil {
		t.Fatal(err)
	}
	seen := map[string]bool{}
	for _, name := range []string{"CLDRLocaleMatcherTest", "GoLocaleMatcherTest"} {
		data, err := os.Open(filepath.Join("testdata", name+".txt"))
		if err != nil {
			t.Fatal(err)
		}
		scan := bufio.NewScanner(data)
		for scan.Scan() {
			line, _, _ := strings.Cut(scan.Text(), "#")
			cols := strings.Split(line, ";")
			if len(cols) < 3 {
				continue
			}
			rawHave, have, supported := fixtureTags(cols[0])
			rawWant, want, _ := fixtureTags(cols[1])
			key := strings.Join(rawWant, ",") + "|" + strings.Join(rawHave, ",")
			if seen[key] {
				continue
			}
			seen[key] = true
			result := ""
			if len(have) > 0 && len(want) > 0 {
				_, i, confidence := NewMatcher(have).Match(want...)
				if confidence >= High {
					result = supported[i]
				}
			}
			if _, err := fmt.Fprintf(out, "%s|%s\n", key, result); err != nil {
				t.Fatal(err)
			}
		}
		if err := scan.Err(); err != nil {
			t.Fatal(err)
		}
		data.Close()
	}
	if err := out.Close(); err != nil {
		t.Fatal(err)
	}
}
