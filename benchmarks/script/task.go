package main

import (
	"bufio"
	"fmt"
	"os"
	"strings"
)

func main() {
	switch os.Args[1] {
	case "start":
		fmt.Println(6 * 7)
	case "compute":
		var s int64 = 1
		for i := int64(0); i < 200000; i++ {
			s = (s*31 + i) % 1000000007
		}
		fmt.Println(s)
	case "filter":
		in := bufio.NewScanner(os.Stdin)
		for in.Scan() {
			text := strings.TrimSpace(in.Text())
			if strings.HasPrefix(text, "ERR ") {
				fmt.Println(text)
			}
		}
		if err := in.Err(); err != nil {
			panic(err)
		}
	default:
		panic("invalid workload")
	}
}
