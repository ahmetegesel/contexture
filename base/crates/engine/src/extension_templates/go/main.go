// The @@NAME@@ skeleton command: greet a topic and record the greeting in the module's own
// store through ctx _data, the private doorway. The program names no driver and no storage path.
package main

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
)

func refuse(text string) {
	fmt.Fprintln(os.Stderr, "hello: "+text)
	os.Exit(2)
}

func main() {
	args := os.Args[1:]
	if len(args) > 1 {
		refuse("usage: ctx @@NAME@@ hello [<topic>]")
	}
	topic := "world"
	if len(args) == 1 {
		topic = args[0]
	}
	root := os.Getenv("CTX_ROOT")
	if root == "" {
		refuse("run this module through the engine (CTX_ROOT is not set)")
	}
	ctx := os.Getenv("CTX_BIN")
	if ctx == "" {
		ctx = filepath.Join(root, ".contexture", "ctx")
	}
	wire := "item=record\ncontainer=greeting\naddress=" + topic + "\ntext ::\n  hello, " + topic + "\n"
	cmd := exec.Command(ctx, "_data", "record-write")
	cmd.Stdin = strings.NewReader(wire)
	out, err := cmd.CombinedOutput()
	if err != nil {
		refuse("ctx _data record-write " + topic + " failed: " + strings.TrimSpace(string(out)))
	}
	fmt.Println("hello, " + topic)
}
