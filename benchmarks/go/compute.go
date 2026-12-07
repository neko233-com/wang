package main

import (
	"fmt"
	"os"
	"strconv"
	"time"
)

var sinkInt int64
var sinkFloat float64

func main() {
	n := 100000000
	if len(os.Args) > 1 {
		n, _ = strconv.Atoi(os.Args[1])
	}
	var sum int64 = 0
	var acc float64 = 0.0
	// warm-up round
	for i := 0; i < 100000; i++ {
		sum = sum*31 + int64(i%10007)
		acc += float64(i) * 0.5
	}
	start := time.Now()
	for i := 0; i < n; i++ {
		sum = sum*31 + int64(i%10007)
		acc += float64(i) * 0.5
	}
	sinkInt = sum
	sinkFloat = acc
	fmt.Printf("compute n=%d sum=%d acc=%.1f ms=%d\n", n, sinkInt, sinkFloat, time.Since(start).Milliseconds())
}
