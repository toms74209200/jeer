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
 * both: for 0.java, 1.java and so on in a directory it prints a line with "accepted", "endless", the place of the
 * first error as line:column, or "nowhere" for a refusal without a place, then the class of an exception that is no
 * refusal, and the first line of the message, with a tab before each.
 */
public class RefusalPlaces {
    static final long SECONDS = 20;
    static final int PASSES = 10;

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

    static String firstLine(Object message) {
        return String.valueOf(message).split("\n", 2)[0];
    }

    static String answer(String profile, Path file) throws Exception {
        // Spotless reads the line ends so.
        String read = Files.readString(file);
        String source = read.contains("\r\n") ? read.replace("\r", "") : read.replace('\r', '\n');
        try {
            settle(profile, source);
            return "accepted\t\t";
        } catch (FormatterException refusal) {
            FormatterDiagnostic first = refusal.diagnostics().get(0);
            String place = first.line() > 0 ? first.line() + ":" + first.column() : "nowhere";
            return place + "\t\t" + firstLine(first.message());
        } catch (RuntimeException | Error crash) {
            String name = crash.getClass().getName();
            return "nowhere\t" + name + "\t" + firstLine(crash.getMessage() == null ? name : crash.getMessage());
        }
    }

    static String within(Callable<String> answer) throws Exception {
        FutureTask<String> task = new FutureTask<>(answer);
        Thread thread = new Thread(task);
        thread.setDaemon(true);
        thread.start();
        try {
            return task.get(SECONDS, TimeUnit.SECONDS);
        } catch (TimeoutException endless) {
            return "endless\t\t";
        }
    }

    public static void main(String[] args) throws Exception {
        ExecutorService pool = Executors.newFixedThreadPool(Runtime.getRuntime().availableProcessors());
        List<Future<String>> answers = new ArrayList<>();
        for (int i = 0; Files.exists(Path.of(args[1], i + ".java")); i++) {
            Path file = Path.of(args[1], i + ".java");
            answers.add(pool.submit(() -> within(() -> answer(args[0], file))));
        }
        PrintStream out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        for (Future<String> answer : answers) {
            out.print(answer.get() + "\n");
        }
        out.flush();
        System.exit(0);
    }
}
