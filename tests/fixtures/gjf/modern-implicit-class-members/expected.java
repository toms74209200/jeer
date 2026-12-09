import java.util.List;

/** The greeting. */
String greeting = "Hello";

int count = 2, total;
List<String> names = new java.util.ArrayList<>();

@SuppressWarnings("unused")
void main() {
  names.add(greeting.toUpperCase());
  System.out.println(new StringBuilder(greeting).append(count));
}

static <T> T first(List<T> items) {
  return items.get(0);
}

record Point(int x, int y) {}

class Inner {
  int value;
}
