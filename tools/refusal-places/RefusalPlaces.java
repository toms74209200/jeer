import com.google.googlejavaformat.FormatterDiagnostic;
import com.google.googlejavaformat.java.Formatter;
import com.google.googlejavaformat.java.FormatterException;
import com.google.googlejavaformat.java.ImportOrderer;
import com.google.googlejavaformat.java.JavaFormatterOptions.Style;
import com.google.googlejavaformat.java.RemoveUnusedImports;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

/**
 * Spotless reports the line of a refusal but not its column. This asks the google-java-format Spotless runs for
 * both: for 0.java, 1.java and so on in a directory it prints the line of an Answer each.
 */
public class RefusalPlaces {
    static final long SECONDS = 20;
    static final int PASSES = 10;

    /** A line for scripts/rare-forms.py, with a tab before each part and the first line of a message. */
    sealed interface Answer {
        String line();
    }

    record Accepted() implements Answer {
        public String line() {
            return "accepted";
        }
    }

    record Endless() implements Answer {
        public String line() {
            return "endless";
        }
    }

    record Refused(FormatterDiagnostic first) implements Answer {
        public String line() {
            String place = first.line() > 0 ? first.line() + ":" + first.column() : "";
            return "refused\t" + place + "\t" + firstLine(first.message());
        }
    }

    record Crashed(Throwable crash) implements Answer {
        public String line() {
            String name = crash.getClass().getName();
            return "crashed\t" + name + "\t" + firstLine(crash.getMessage() == null ? name : crash.getMessage());
        }
    }

    static String format(String profile, String source) throws FormatterException {
        if (profile.equals("unused-imports")) {
            return RemoveUnusedImports.removeUnusedImports(source);
        }
        String formatted = new Formatter().formatSource(source);
        return ImportOrderer.reorderImports(RemoveUnusedImports.removeUnusedImports(formatted), Style.GOOGLE);
    }

    /** Spotless formats until the text stays as it is, so a refusal can come from the text of an earlier pass. */
    static void settle(String profile, String source) throws FormatterException {
        String text = source;
        for (int pass = 0; pass < PASSES; pass++) {
            String formatted = format(profile, text);
            if (formatted.equals(text)) {
                return;
            }
            text = formatted;
        }
    }

    static String firstLine(String message) {
        return message.split("\n", 2)[0];
    }

    static Answer answer(String profile, Path file) throws Exception {
        // Spotless reads the line ends so.
        String read = Files.readString(file);
        String source = read.contains("\r\n") ? read.replace("\r", "") : read.replace('\r', '\n');
        try {
            settle(profile, source);
            return new Accepted();
        } catch (FormatterException refusal) {
            return new Refused(refusal.diagnostics().get(0));
        } catch (RuntimeException | Error crash) {
            return new Crashed(crash);
        }
    }

    static Answer within(Callable<Answer> answer) throws Exception {
        FutureTask<Answer> task = new FutureTask<>(answer);
        Thread thread = new Thread(task);
        thread.setDaemon(true);
        thread.start();
        try {
            return task.get(SECONDS, TimeUnit.SECONDS);
        } catch (TimeoutException endless) {
            return new Endless();
        }
    }

    public static void main(String[] args) throws Exception {
        ExecutorService pool = Executors.newFixedThreadPool(Runtime.getRuntime().availableProcessors());
        List<Future<Answer>> answers = new ArrayList<>();
        for (int i = 0; Files.exists(Path.of(args[1], i + ".java")); i++) {
            Path file = Path.of(args[1], i + ".java");
            answers.add(pool.submit(() -> within(() -> answer(args[0], file))));
        }
        PrintStream out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        for (Future<Answer> answer : answers) {
            out.print(answer.get().line() + "\n");
        }
        out.flush();
        System.exit(0);
    }
}
