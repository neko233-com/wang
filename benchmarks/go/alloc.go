package main

import (
	"fmt"
	"time"
)

var sink int64

func main() {
	const n = 200000
	var acc int64
	// warm-up round
	for i := 0; i < 2000; i++ {
		xs := []int{i}
		m := map[string]int{"item": i}
		s := fmt.Sprintf("item-%d", i)
		m[s] = i
		acc += int64(xs[0]) + int64(m[s])
	}
	start := time.Now()
	for i := 0; i < n; i++ {
		xs := []int{i}
		m := map[string]int{}
		s := fmt.Sprintf("item-%d", i)
		m[s] = i
		acc += int64(xs[0]) + int64(m[s])
	}
	sink = acc
	fmt.Printf("alloc n=%d sink=%d ms=%d\n", n, sink, time.Since(start).Milliseconds())
}
