// This file is copied into the pinned module's internal/language package for generation only.
package language

import "strings"

func PlicoGrandfathered() []string {
	var tags []string
	for encoded := range grandfatheredMap {
		tags = append(tags, strings.TrimRight(string(encoded[:]), "\x00"))
	}
	return tags
}

func PlicoVariants() []string {
	var tags []string
	for name := range variantIndex {
		tags = append(tags, name)
	}
	return tags
}
