package main

import (
	"fmt"
	"os"
	"strconv"
	"time"
)

func main() {
	n := 100000
	if len(os.Args) > 1 {
		n, _ = strconv.Atoi(os.Args[1])
	}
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
	fmt.Printf("concurrency n=%d ms=%d\n", n, time.Since(start).Milliseconds())
}
