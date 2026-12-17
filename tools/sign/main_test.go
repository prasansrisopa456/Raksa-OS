package main

import (
	"os"
	"path/filepath"
	"testing"
)

func TestSignVerify(t *testing.T) {
	d := t.TempDir()
	p := func(n string) string { return filepath.Join(d, n) }
	must := func(err error) {
		t.Helper()
		if err != nil {
			t.Fatal(err)
		}
	}
	rejected := func(name string, err error) {
		t.Helper()
		if err == nil {
			t.Fatalf("%s: ต้องไม่ผ่าน", name)
		}
	}
	image := p("image.bin")
	must(os.WriteFile(image, []byte("raksa image"), 0o644))
	must(run([]string{"keygen", p("a.key"), p("a.pub")}))
	must(run([]string{"keygen", p("b.key"), p("b.pub")}))
	must(run([]string{"sign", p("a.key"), image}))
	must(run([]string{"verify", p("a.pub"), image}))

	info, err := os.Stat(p("a.key"))
	must(err)
	if info.Mode().Perm() != 0o600 {
		t.Fatalf("กุญแจลับต้องเป็น 0600 ได้ %v", info.Mode().Perm())
	}
	rejected("เขียนทับกุญแจ", run([]string{"keygen", p("a.key"), p("c.pub")}))
	rejected("กุญแจคนอื่น", run([]string{"verify", p("b.pub"), image}))

	var good signature
	must(readJSON(image+".sig", &good))
	write := func(s signature) {
		must(os.Remove(image + ".sig"))
		must(createJSON(image+".sig", 0o644, s))
	}
	flip := func(b []byte) []byte {
		c := append([]byte(nil), b...)
		c[0] ^= 1
		return c
	}
	// เสียหรือหายแค่ตัวเดียวก็ต้องไม่ผ่าน
	for name, s := range map[string]signature{
		"ML-DSA เสีย":   {flip(good.MLDSA65), good.Ed25519},
		"Ed25519 เสีย":  {good.MLDSA65, flip(good.Ed25519)},
		"ไม่มี ML-DSA":  {nil, good.Ed25519},
		"ไม่มี Ed25519": {good.MLDSA65, nil},
	} {
		write(s)
		rejected(name, run([]string{"verify", p("a.pub"), image}))
	}

	write(good)
	must(os.WriteFile(image, []byte("raksa imagE"), 0o644))
	rejected("ไฟล์ถูกแก้", run([]string{"verify", p("a.pub"), image}))
}
