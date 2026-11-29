// Package main greets whoever asks.
package main

import (
	"fmt"
	str "strings"
)

//go:generate go run gen.go

// Greeter says hello.
type Greeter struct {
	Name  string `json:"user_name,omitempty"`
	count int
}

/* Greet builds the greeting. */
func Greet(person string, extra ...string) string {
	message := "Hello\nworld"
	raw := `raw text`
	letter := 'x'
	for index, item := range extra {
		fmt.Println(index, item)
	}
	return str.ToUpper(message + raw)
}

// The version.
var version = "1.0"
const limit = 3
