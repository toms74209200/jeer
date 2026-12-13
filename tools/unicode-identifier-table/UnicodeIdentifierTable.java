public class UnicodeIdentifierTable {
    interface Test {
        boolean of(char c);
    }

    static void ranges(String name, Test test) {
        System.out.println("pub const " + name + ": &[(u16, u16)] = &[");
        int start = -1;
        for (int c = 0; c <= Character.MAX_VALUE + 1; c++) {
            boolean in = c <= Character.MAX_VALUE && test.of((char) c);
            if (in && start < 0) {
                start = c;
            } else if (!in && start >= 0) {
                System.out.printf("    (0x%X, 0x%X),%n", start, c - 1);
                start = -1;
            }
        }
        System.out.println("];");
    }

    public static void main(String[] args) {
        ranges("START", Character::isUnicodeIdentifierStart);
        System.out.println();
        ranges("PART", Character::isUnicodeIdentifierPart);
        System.out.println();
        ranges("JAVA_START", Character::isJavaIdentifierStart);
        System.out.println();
        ranges("JAVA_PART", Character::isJavaIdentifierPart);
    }
}
