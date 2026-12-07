package main

import (
	"fmt"
	"time"
)

func main() {
	const n = 1000
	ch := make(chan int, n)
	start := time.Now()
	for i := 0; i < n; i++ {
		go func() { ch <- 1 }()
	}
	sum := 0
	for i := 0; i < n; i++ {
		sum += <-ch
	}
	fmt.Printf("spawn n=%d sum=%d ms=%d\n", n, sum, time.Since(start).Milliseconds())
}
