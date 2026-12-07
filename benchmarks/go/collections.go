package main

import (
	"fmt"
	"os"
	"strconv"
	"time"
)

var sink int

func main() {
	n := 1000000
	if len(os.Args) > 1 {
		n, _ = strconv.Atoi(os.Args[1])
	}
	xs := make([]int, 0, n)
	m := make(map[int]int, n)
	var hit int
	// warm-up round
	for i := 0; i < 10000; i++ {
		xs = append(xs, i)
		m[i] = i * 7
	}
	start := time.Now()
	for i := 0; i < n; i++ {
		xs = append(xs, i)
		m[i] = i * 7
		if xs[i] == i {
			hit++
		}
		if m[i] == i*7 {
			hit++
		}
	}
	sink = hit
	fmt.Printf("collections n=%d hit=%d ms=%d\n", n, sink, time.Since(start).Milliseconds())
}
