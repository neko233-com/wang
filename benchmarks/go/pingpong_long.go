package main

import (
	"fmt"
	"time"
)

func main() {
	const n = 200000
	inbox := make(chan int, 1)
	outbox := make(chan int, 1)
	go func() {
		for value := range inbox {
			if value < 0 {
				return
			}
			outbox <- value
		}
	}()
	start := time.Now()
	for i := 0; i < n; i++ {
		inbox <- i
		<-outbox
	}
	inbox <- -1
	fmt.Printf("pingpong n=%d ms=%d\n", n, time.Since(start).Milliseconds())
}
