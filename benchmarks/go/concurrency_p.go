package main

import (
	"fmt"
	"os"
	"strconv"
	"time"
)

func main() {
	P := 2
	M := 5000
	if len(os.Args) > 1 {
		P, _ = strconv.Atoi(os.Args[1])
	}
	if len(os.Args) > 2 {
		M, _ = strconv.Atoi(os.Args[2])
	}
	inbox := make(chan int, P*M)
	outbox := make(chan int, P*M)
	for g := 0; g < P; g++ {
		go func() {
			for v := range inbox {
				if v < 0 {
					return
				}
				outbox <- v
			}
		}()
	}
	total := P * M
	start := time.Now()
	for i := 0; i < total; i++ {
		inbox <- i
	}
	var back int64
	for i := 0; i < total; i++ {
		back += int64(<-outbox)
	}
	for g := 0; g < P; g++ {
		inbox <- -1
	}
	fmt.Printf("conc_p P=%d M=%d back=%d ms=%d\n", P, M, back, time.Since(start).Milliseconds())
}
