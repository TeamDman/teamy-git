package app.teamy.git;

import java.util.Arrays;
import java.util.Collections;

public class DiffReferenceTest {
    public static void main(String[] args) {
        String tick = String.valueOf((char) 96);
        String review = "SFM <pinned> " + tick;
        String path = "src/a " + tick + "b.java";
        String block = DiffReference.markdown(review, path, Arrays.asList(
            new DiffReference.Line("context", 17L, 20L, "\tkeep();  "),
            new DiffReference.Line("deleted", 18L, null, "gone(Ω);"),
            new DiffReference.Line("added", null, 21L, "newName(\"" + tick + tick + tick + "\");"),
            new DiffReference.Line("context", 40L, 50L, "presentAgain();")));
        check(block.contains("Review: " + tick + tick + " " + review + " " + tick + tick), "review Markdown backtick escaped");
        check(block.contains("File: " + tick + tick + path + tick + tick), "path is exact");
        check(block.contains("Base: 17–18, 40\nHead: 20–21, 50"), "side ranges accurately omit gaps");
        String fence = tick + tick + tick + tick;
        check(block.contains(fence + "diff\n \tkeep();  \n-gone(Ω);\n+newName("), "tabs, trailing spaces, Unicode and markers preserved");
        check(block.endsWith("\n presentAgain();\n" + fence), "last context row and fence");
        String one = DiffReference.markdown("Sample", "One.java",
            Collections.singletonList(new DiffReference.Line("added", null, 91L, "")));
        check(one.contains("Base: none\nHead: 91"), "absent side is not invented");
        check(one.endsWith("diff\n+\n" + tick + tick + tick), "added blank row preserved");
        check(DiffReference.rowLabel(new DiffReference.Line("context", 1L, 2L, "x"))
            .equals("Base line 1, Head line 2"), "accessible base and head coordinates");
        boolean rejected = false;
        try { DiffReference.markdown("Empty", "None.java", Collections.emptyList()); }
        catch (IllegalArgumentException expected) { rejected = true; }
        check(rejected, "empty selection rejected");
        System.out.println("PASS: nine diff reference formatting assertions.");
    }

    private static void check(boolean condition, String what) {
        if (!condition) throw new AssertionError(what);
    }
}
