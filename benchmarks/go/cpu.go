package main

import (
	"fmt"
	"time"
)

var sink int64

func main() {
	const n = 10000000
	start := time.Now()
	var sum int64 = 0
	for i := 0; i < n; i++ {
		sum = sum*31 + int64(i)
	}
	sink = sum
	fmt.Printf("cpu n=%d sum=%d ms=%d\n", n, sink, time.Since(start).Milliseconds())
}
