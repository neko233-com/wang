package main

import (
	"fmt"
	"os"
	"strconv"
	"time"
)

var sink string

func main() {
	n := 100000
	if len(os.Args) > 1 {
		n, _ = strconv.Atoi(os.Args[1])
	}
	tag := "wang"
	var out string
	// warm-up round
	for i := 0; i < 1000; i++ {
		out += fmt.Sprintf("item-%s-%d", tag, i%100)
	}
	start := time.Now()
	for i := 0; i < n; i++ {
		out += fmt.Sprintf("item-%s-%d", tag, i)
	}
	sink = out
	fmt.Printf("strings n=%d len=%d ms=%d\n", n, len(sink), time.Since(start).Milliseconds())
}
