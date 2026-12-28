EXE = scarry

ifeq ($(OS),Windows_NT)
NAME := $(EXE).exe
else
NAME := $(EXE)
endif

native:
	cargo rustc --release --bin scarry -- --emit link=$(NAME)
