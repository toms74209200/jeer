import com.google.common.collect.ImmutableList;
import com.google.googlejavaformat.Doc.FillMode;
import com.google.googlejavaformat.Doc.Token.RealOrImaginary;
import com.google.googlejavaformat.Indent;
import com.google.googlejavaformat.Input;
import com.google.googlejavaformat.Output.BreakTag;
import com.google.googlejavaformat.layout.Doc;
import com.google.googlejavaformat.layout.LayoutBuilder;
import com.google.googlejavaformat.layout.LayoutSolver;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Optional;

public class LayoutCases {
    static Doc text(String s) {
        return new Doc.Text(s);
    }

    static Doc.Break brk(Doc.BreakMode mode, String flat, int indent) {
        return new Doc.Break(mode, flat, Indent.Const.make(indent, 1), Optional.empty());
    }

    static Doc.Group group(int indent, Doc... docs) {
        return new Doc.Group(Indent.Const.make(indent, 1), ImmutableList.copyOf(docs));
    }

    static final String LAYOUT = "com.google.googlejavaformat.layout.LayoutBuilder$";

    static Doc marker(LayoutBuilder.HugPoint point) throws ReflectiveOperationException {
        Field marker = LayoutBuilder.HugPoint.class.getDeclaredField("marker");
        marker.setAccessible(true);
        return (Doc) marker.get(point);
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    static Object level(int indent, int hugged, String role, LayoutBuilder.HugPoint point, boolean nextLine, Object... items)
            throws ReflectiveOperationException {
        Class<?> roles = Class.forName(LAYOUT + "HugRole");
        Class<?> opens = Class.forName(LAYOUT + "Open");
        Class<?> levels = Class.forName(LAYOUT + "LevelBuilder");
        Constructor<?> open = opens.getDeclaredConstructor(Indent.class, Indent.class, roles, LayoutBuilder.HugPoint.class, boolean.class);
        open.setAccessible(true);
        Constructor<?> level = levels.getDeclaredConstructor(opens);
        level.setAccessible(true);
        Method add = levels.getDeclaredMethod("add", Object.class);
        add.setAccessible(true);
        Object built = level.newInstance(
                open.newInstance(Indent.Const.make(indent, 1), Indent.Const.make(hugged, 1), Enum.valueOf((Class) roles, role), point, nextLine));
        for (Object item : items) {
            add.invoke(built, item);
        }
        return built;
    }

    static Object arguments(Object... items) throws ReflectiveOperationException {
        return level(0, 0, "ARGUMENTS", null, true, items);
    }

    static Doc huggable(int indent, int hugged, LayoutBuilder.HugPoint point, boolean nextLine, Object... items)
            throws ReflectiveOperationException {
        Object level = level(indent, hugged, "HUGGABLE", point, nextLine, items);
        Method build = level.getClass().getDeclaredMethod("build");
        build.setAccessible(true);
        return (Doc) build.invoke(level);
    }

    static LayoutBuilder builder(String source) throws ReflectiveOperationException {
        Constructor<?> input = Class.forName("com.google.googlejavaformat.java.JavaInput").getDeclaredConstructor(String.class);
        input.setAccessible(true);
        return new LayoutBuilder((Input) input.newInstance(source), null);
    }

    static void tokens(LayoutBuilder builder, String... tokens) {
        for (String token : tokens) {
            builder.token(token, RealOrImaginary.REAL, Indent.Const.ZERO, Optional.empty());
        }
    }

    static void prefix(String name, Doc doc) {
        System.out.println(name + "\t" + (doc instanceof Doc.Choice choice ? String.valueOf(choice.prefixWidth()) : "no choice"));
    }

    static void show(String name, Doc doc, int width) {
        String out = LayoutSolver.format(doc, width);
        System.out.println(name + "\t" + out.replace("\\", "\\\\").replace("\n", "\\n"));
    }

    public static void main(String[] args) throws ReflectiveOperationException {
        for (Doc.BreakMode mode : Doc.BreakMode.values()) {
            for (int width : new int[] {20, 8}) {
                show("modes/" + mode + "/" + width,
                        group(0, text("aaa"), brk(mode, " ", 4), text("bbb"), brk(mode, " ", 4), text("ccc")),
                        width);
            }
        }
        show("previous-too-wide",
                group(0, text("a"), brk(Doc.BreakMode.FILL, " ", 2), text("bbbbbbbbbbbb"), brk(Doc.BreakMode.FILL, " ", 2), text("c")),
                10);
        show("nested",
                group(2, text("return"), brk(Doc.BreakMode.UNIFIED, " ", 4),
                        group(0, text("f("), brk(Doc.BreakMode.UNIFIED, "", 4), text("x)")),
                        Doc.Space.INSTANCE, text("+ y;")),
                12);
        for (int width : new int[] {30, 12}) {
            BreakTag tag = new BreakTag();
            show("tagged/" + width,
                    group(0, text("first"), new Doc.Break(Doc.BreakMode.UNIFIED, " ", Indent.Const.make(4, 1), Optional.of(tag)),
                            text("second"),
                            new Doc.Break(Doc.BreakMode.UNIFIED, " ", Indent.If.make(tag, Indent.Const.make(8, 1), Indent.Const.make(2, 1)), Optional.empty()),
                            text("third")),
                    width);
        }
        for (int width : new int[] {40, 20, 12}) {
            LayoutBuilder.HugPoint point = LayoutBuilder.newHugPoint();
            Doc.Group body = group(0, text("{"), brk(Doc.BreakMode.FORCED, "", 2), text("work();"), brk(Doc.BreakMode.FORCED, "", 0), text("}"));
            show("choice/" + width,
                    huggable(0, 0, point, false,
                            text("call("), brk(Doc.BreakMode.UNIFIED, "", 4), group(0, text("x ->"), marker(point), Doc.Space.INSTANCE, body), text(")")),
                    width);
        }
        for (int width : new int[] {40, 16}) {
            LayoutBuilder.HugPoint point = LayoutBuilder.newHugPoint();
            show("choice-next-line/" + width,
                    huggable(0, 0, point, true, text("f("), brk(Doc.BreakMode.UNIFIED, "", 4), text("x ->"), marker(point), text(" g(x))")),
                    width);
        }
        LayoutBuilder.HugPoint nextLine = LayoutBuilder.newHugPoint();
        show("choice-next-line-fallback",
                huggable(0, 0, nextLine, true,
                        text("callSomething("), brk(Doc.BreakMode.UNIFIED, "", 4), text("x ->"), marker(nextLine), text(" gg(xx))")),
                20);
        for (int width : new int[] {24, 14}) {
            BreakTag trialTag = new BreakTag();
            LayoutBuilder.HugPoint innerPoint = LayoutBuilder.newHugPoint();
            LayoutBuilder.HugPoint outerPoint = LayoutBuilder.newHugPoint();
            Doc.Group inner = group(0, text("{"), brk(Doc.BreakMode.FORCED, "", 2), text("b();"), brk(Doc.BreakMode.FORCED, "", 0), text("}"));
            Doc innerChoice = huggable(0, 0, innerPoint, false,
                    text("g("), brk(Doc.BreakMode.UNIFIED, "", 4), group(0, text("y ->"), marker(innerPoint), Doc.Space.INSTANCE, inner), text(")"));
            Doc.Group outerBody = group(0, text("{"),
                    new Doc.Break(Doc.BreakMode.UNIFIED, "", Indent.Const.make(2, 1), Optional.of(trialTag)),
                    innerChoice,
                    new Doc.Break(Doc.BreakMode.UNIFIED, "", Indent.If.make(trialTag, Indent.Const.make(0, 1), Indent.Const.make(6, 1)), Optional.empty()),
                    text("}"));
            show("nested-choice/" + width,
                    huggable(0, 0, outerPoint, false,
                            text("f("), brk(Doc.BreakMode.UNIFIED, "", 4), group(0, text("x ->"), marker(outerPoint), Doc.Space.INSTANCE, outerBody), text(")")),
                    width);
        }
        LayoutBuilder.HugPoint headerPoint = LayoutBuilder.newHugPoint();
        Doc.Group hugged = group(0, text("{"), brk(Doc.BreakMode.FORCED, "", 2), text("a();"), brk(Doc.BreakMode.FORCED, "", 0), text("}"));
        show("header",
                group(0, Doc.HeaderMark.START, text("if ("),
                        huggable(0, 0, headerPoint, false,
                                text("run("), brk(Doc.BreakMode.UNIFIED, "", 4), group(0, text("() ->"), marker(headerPoint), Doc.Space.INSTANCE, hugged), text(")")),
                        text(")"), Doc.HeaderMark.END, text(" {}")),
                30);
        for (int width : new int[] {40, 14, 10}) {
            LayoutBuilder.HugPoint point = LayoutBuilder.newHugPoint();
            Doc.Group body = group(0, text("{"), brk(Doc.BreakMode.FORCED, "", 2), text("work();"), brk(Doc.BreakMode.FORCED, "", 0), text("}"));
            show("hugged-arguments/" + width,
                    huggable(4, 2, point, false,
                            text("call"),
                            arguments(text("("), brk(Doc.BreakMode.UNIFIED, "", 4),
                                    group(0, text("x ->"), marker(point), Doc.Space.INSTANCE, body),
                                    brk(Doc.BreakMode.UNIFIED, " ", 0), text(")"))),
                    width);
        }
        LayoutBuilder.HugPoint firstLine = LayoutBuilder.newHugPoint();
        show("hugged-first-line",
                huggable(0, 0, firstLine, false,
                        text("f("), brk(Doc.BreakMode.UNIFIED, "", 4),
                        group(0, text("x ->"), marker(firstLine), Doc.Space.INSTANCE,
                                group(0, text("{"), brk(Doc.BreakMode.FORCED, "", 2), text("work();"), brk(Doc.BreakMode.FORCED, "", 0), text("}"))),
                        text(","), text("/* a\n b */"), text(")")),
                12);
        show("multiline-text-column",
                group(0, text("/* a\n b */"), Doc.Space.INSTANCE, group(0, text("c"), brk(Doc.BreakMode.UNIFIED, " ", 4), text("d"))),
                40);
        for (FillMode separator : new FillMode[] {FillMode.UNIFIED, FillMode.FORCED}) {
            LayoutBuilder.HugPoint point = LayoutBuilder.newHugPoint();
            LayoutBuilder builder = builder("f(a, x { g; })");
            tokens(builder, "f");
            builder.openHuggable(Indent.Const.make(4, 1), Indent.Const.ZERO, point, true);
            tokens(builder, "(");
            builder.breakOp(FillMode.UNIFIED, "", Indent.Const.make(4, 1));
            builder.openHuggedArguments();
            tokens(builder, "a", ",");
            builder.breakOp(separator, " ", Indent.Const.ZERO);
            tokens(builder, "x");
            builder.hugPoint(point);
            builder.space();
            builder.open(Indent.Const.ZERO);
            tokens(builder, "{");
            builder.forcedBreak(Indent.Const.make(2, 1));
            tokens(builder, "g", ";");
            builder.forcedBreak();
            tokens(builder, "}");
            builder.close();
            builder.close();
            tokens(builder, ")");
            builder.close();
            builder.drain();
            show("built/hugged-arguments/" + separator, builder.build(), 100);
        }
        LayoutBuilder.HugPoint flatPoint = LayoutBuilder.newHugPoint();
        show("flat",
                group(0, text("a"), Doc.Space.INSTANCE, group(0, text("b"), brk(Doc.BreakMode.UNIFIED, ", ", 4), text("c")), Doc.HeaderMark.START,
                        huggable(0, 0, flatPoint, true, text("d"), arguments(text("("), marker(flatPoint), brk(Doc.BreakMode.FILL, "-", 0), text(")"))),
                        Doc.HeaderMark.END),
                40);
        LayoutBuilder.HugPoint point = LayoutBuilder.newHugPoint();
        LayoutBuilder.HugPoint other = LayoutBuilder.newHugPoint();
        prefix("prefix/after-a-break", huggable(0, 0, point, true, text("ab"), brk(Doc.BreakMode.UNIFIED, " ", 0), marker(point)));
        prefix("prefix/in-the-arguments",
                huggable(0, 0, point, true, text("ab"), arguments(text("("), brk(Doc.BreakMode.FILL, " ", 0), group(0, text("c"), marker(point)))));
        prefix("prefix/forced-break", huggable(0, 0, point, true, text("ab"), marker(point), brk(Doc.BreakMode.FORCED, "", 0)));
        prefix("prefix/forced-break-in-the-arguments",
                huggable(0, 0, point, true, text("ab"), marker(point), arguments(brk(Doc.BreakMode.FORCED, "", 0))));
        prefix("prefix/break-with-a-line-break", huggable(0, 0, point, true, text("ab"), brk(Doc.BreakMode.UNIFIED, "\n", 0), marker(point)));
        prefix("prefix/no-marker", huggable(0, 0, point, true, text("ab"), marker(other)));
        show("lines",
                group(2, text("s ="), brk(Doc.BreakMode.FORCED, " ", 4),
                        new Doc.Lines(ImmutableList.of("\"\"\"", "  a", "", "b", "\"\"\";"), Doc.EMPTY_RANGE)),
                20);
        show("multiline-text", group(0, text("x"), Doc.Space.INSTANCE, text("/* a\n b */"), Doc.Space.INSTANCE, text("y")), 40);
    }
}
