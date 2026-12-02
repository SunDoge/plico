// This generator runs inside the pinned golang.org/x/text/language package.
package language

import (
	"fmt"
	lang "golang.org/x/text/internal/language"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"testing"
)

func TestExportPlicoRules(t *testing.T) {
	var rows []string
	row := func(pattern string, args ...any) { rows = append(rows, fmt.Sprintf(pattern, args...)) }
	// Query the compiled index so both directed intelligibility and macrolanguage
	// relationships use the same confidence conversion as NewMatcher.
	profiles := map[string]int{}
	// newMatcher installs exact originals, maximized languages, intelligibility
	// rules in distance order, then canonical aliases. A later offer with
	// identical script, region and variants is shadowed by the earlier one.
	priority := map[[2]uint16]int{}
	insert := func(want, have uint16, p int) {
		key := [2]uint16{want, have}
		if _, ok := priority[key]; !ok {
			priority[key] = p
		}
	}
	for i, m := range matchLang {
		insert(m.want, m.have, i+2)
		if !m.oneway {
			insert(m.have, m.want, i+2)
		}
	}
	for i, a := range lang.AliasMap {
		insert(a.From, a.To, i+len(matchLang)+2)
		if lang.AliasTypes[i] != lang.Macro {
			insert(a.To, a.From, i+len(matchLang)+2)
		}
	}
	for _, have := range lang.BaseLanguages() {
		tag := lang.Tag{LangID: have}
		base, maxLanguage := makeHaveTag(tag, 0)
		if base.maxScript != 0 && base.maxRegion != 0 {
			var exceptions []string
			// Preserve macro-region specialization (en-001 -> en-US) and script-local geography.
			for i := 1; i <= lang.NumRegions; i++ {
				r := lang.Region(i)
				if r.Canonicalize() != r {
					continue
				}
				h, _ := makeHaveTag(lang.Tag{LangID: have, RegionID: r}, 0)
				if h.maxRegion != r || h.maxScript != base.maxScript {
					exceptions = append(exceptions, fmt.Sprintf("%s %s %s", r, h.maxScript, h.maxRegion))
				}
			}
			for i := 1; i <= lang.NumScripts; i++ {
				script := lang.Script(i)
				if _, resolved, _ := Make("und-" + script.String()).Raw(); resolved.String() != script.String() {
					continue
				}
				h, _ := makeHaveTag(lang.Tag{LangID: have, ScriptID: script}, 0)
				if h.maxRegion != base.maxRegion || h.maxScript != script {
					exceptions = append(exceptions, fmt.Sprintf("%s %s %s", script, h.maxScript, h.maxRegion))
				}
			}
			profile := strings.Join(exceptions, ";")
			id, exists := profiles[profile]
			if !exists {
				id = len(profiles)
				profiles[profile] = id
				for _, exception := range exceptions {
					row("E %d %s", id, exception)
				}
			}
			row("N %s %s %s %d", have, base.maxScript, base.maxRegion, id)
		}
		matcher := newMatcher([]Tag{makeTag(tag)}, nil)
		for want, entry := range matcher.index {
			if want == have || want == 0 || have == 0 {
				continue
			}
			for _, candidate := range entry.haveTags {
				if candidate.conf >= High {
					rank := priority[[2]uint16{uint16(want), uint16(have)}]
					if rank == 0 {
						rank = 65535
					}
					if want == maxLanguage {
						rank = 1
					}
					row("L %s %s %d %d", want, have, candidate.conf, rank)
					break
				}
			}
		}
	}
	for _, tag := range lang.PlicoGrandfathered() {
		row("A %s %s", tag, Make(tag))
	}
	for _, variant := range lang.PlicoVariants() {
		row("V %s", variant)
	}
	// Registered primary subtags, including three-letter aliases and private-use codes.
	const two = 26 * 26
	known := make([]byte, (two+two*26+7)/8)
	for i := 0; i < two+two*26; i++ {
		n, width := i, 2
		if n >= two {
			n -= two
			width = 3
		}
		name := make([]byte, width)
		for pos := width - 1; pos >= 0; pos-- {
			name[pos] = byte(n%26) + 'a'
			n /= 26
		}
		parsed, err := Parse(string(name))
		if err != nil {
			continue
		}
		known[i/8] |= 1 << uint(i%8)
		if parsed.String() != string(name) {
			row("A %s %s", name, parsed)
		}
	}
	if err := os.WriteFile(filepath.Join(filepath.Dir(os.Getenv("PLICO_MATCH_TABLE")), "match-languages.bin"), known, 0644); err != nil {
		t.Fatal(err)
	}
	for _, rule := range matchScript {
		for _, langID := range []uint16{rule.wantLang, rule.haveLang} {
			alternate := altScript(lang.Language(langID), lang.Script(rule.haveScript))
			if alternate != 0 {
				row("S %s %s %s", lang.Language(langID), lang.Script(rule.haveScript), alternate)
			}
		}
	}
	for id, mask := range regionToGroups {
		if mask != 0 {
			row("G %s %d", lang.Region(id), mask)
		}
	}
	for _, entry := range paradigmLocales {
		row("P %s %s %s", lang.Language(entry[0]), lang.Region(entry[1]), lang.Region(entry[2]))
	}
	sort.Strings(rows)
	file, err := os.Create(os.Getenv("PLICO_MATCH_TABLE"))
	if err != nil {
		t.Fatal(err)
	}
	for _, s := range rows {
		fmt.Fprintln(file, s)
	}
	// First applicable regional rule wins; keep source order.
	for _, rule := range matchRegion {
		script := "*"
		if rule.script != 0 {
			script = lang.Script(rule.script).String()
		}
		fmt.Fprintf(file, "R %s %s %d %d\n", lang.Language(rule.lang), script, rule.group, rule.distance)
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
}
