package main

import (
	"fmt"
	"time"
)

var sink int64

func fib(n int) int64 {
	if n < 2 {
		return int64(n)
	}
	return fib(n-1) + fib(n-2)
}

func main() {
	warm := fib(22) // warm-up round
	start := time.Now()
	r := fib(30)
	sink = r
	fmt.Printf("recursion fib30=%d warm=%d ms=%d\n", sink, warm, time.Since(start).Milliseconds())
}
