package main

import (
	"encoding/json"
	"fmt"
	"os"
	"strconv"
	"time"
)

type Doc struct {
	Name    string   `json:"name"`
	Version int      `json:"version"`
	Tags    []string `json:"tags"`
}

var sink int

func main() {
	n := 10000
	if len(os.Args) > 1 {
		n, _ = strconv.Atoi(os.Args[1])
	}
	d := Doc{Name: "wang", Version: 1, Tags: []string{"dev", "game"}}
	var total int
	// warm-up round
	for i := 0; i < 100; i++ {
		b, _ := json.Marshal(d)
		var d2 Doc
		_ = json.Unmarshal(b, &d2)
		total += d2.Version
	}
	start := time.Now()
	for i := 0; i < n; i++ {
		b, err := json.Marshal(d)
		if err != nil {
			panic(err)
		}
		var d2 Doc
		if err := json.Unmarshal(b, &d2); err != nil {
			panic(err)
		}
		total += d2.Version
	}
	sink = total
	fmt.Printf("json n=%d total=%d ms=%d\n", n, sink, time.Since(start).Milliseconds())
}
