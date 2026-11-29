# Builds the thing.
.PHONY: all clean

all: main.o util.o
	$(CC) -o main main.o util.o

# Another comment, over a rule.
clean:
	rm -f *.o

define greet
 echo hi
endef

# The last comment.

# And one more comment.

CC := gcc
CFLAGS += -O2
override LDFLAGS = -lm
export PREFIX ?= /usr
$(info Building everything here)
