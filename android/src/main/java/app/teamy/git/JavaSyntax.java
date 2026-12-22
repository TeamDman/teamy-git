package app.teamy.git;

import android.text.Spannable;
import android.text.SpannableString;
import android.text.style.ForegroundColorSpan;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Highlights one Java diff row without borrowing lexical state from omitted rows. */
final class JavaSyntax {
    private static final int KEYWORD = 0xffd7b5ff;
    private static final int TYPE = 0xff8be7f2;
    private static final int ANNOTATION = 0xffffd78e;
    private static final int STRING = 0xffb9edab;
    private static final int COMMENT = 0xffb6c6d7;
    private static final int NUMBER_COLOR = 0xffffbf91;

    private static final String DIGITS = "[0-9](?:[0-9_]*[0-9])?";
    private static final String HEX = "[0-9a-fA-F](?:[0-9a-fA-F_]*[0-9a-fA-F])?";
    private static final String BINARY = "[01](?:[01_]*[01])?";
    private static final String EXPONENT = "[eE][+-]?" + DIGITS;
    private static final Pattern NUMBER = Pattern.compile(
            "0[xX](?:(?:" + HEX + "(?:\\.(?:" + HEX + ")?)?|\\." + HEX + ")[pP][+-]?"
            + DIGITS + "[fFdD]?|" + HEX + "[lL]?)"
            + "|0[bB]" + BINARY + "[lL]?"
            + "|(?:" + DIGITS + "(?:\\.(?:" + DIGITS + ")?)?|\\." + DIGITS + ")"
            + "(?:" + EXPONENT + ")?[fFdD]?"
            + "|[0-9][0-9_]*[0-9][lL]?");

    private JavaSyntax() {}

    static CharSequence highlight(String text) {
        SpannableString out = new SpannableString(text);
        Matcher numbers = NUMBER.matcher(text);
        int i = 0;
        while (i < text.length()) {
            int cp = text.codePointAt(i);
            if (text.startsWith("//", i)) {
                span(out, i, text.length(), COMMENT);
                break;
            }
            if (text.startsWith("/*", i)) {
                int end = text.indexOf("*/", i + 2);
                if (end == -1) break;
                span(out, i, end + 2, COMMENT);
                i = end + 2;
                continue;
            }
            if (cp == '"' || cp == '\'') {
                String quote = text.startsWith("\"\"\"", i) ? "\"\"\""
                        : cp == '"' ? "\"" : "'";
                int end = quoteEnd(text, i + quote.length(), quote);
                if (end == -1) break;
                span(out, i, end, STRING);
                i = end;
                continue;
            }
            if (cp == '@' && identifierStartsAt(text, i + 1)) {
                int end = identifierEnd(text, i + 1);
                while (end < text.length() && text.charAt(end) == '.'
                        && identifierStartsAt(text, end + 1)) {
                    end = identifierEnd(text, end + 1);
                }
                span(out, i, end, ANNOTATION);
                i = end;
                continue;
            }
            if (Character.isJavaIdentifierStart(cp)) {
                int end = identifierEnd(text, i);
                int color = wordColor(text.substring(i, end));
                if (color != 0) span(out, i, end, color);
                i = end;
                continue;
            }
            if (decimalDigit(cp) || (cp == '.' && i + 1 < text.length()
                    && decimalDigit(text.charAt(i + 1)))) {
                numbers.region(i, text.length());
                if (numbers.lookingAt()) {
                    int end = numbers.end();
                    if (end < text.length() && (text.charAt(end) == 'l'
                            || text.charAt(end) == 'L') && integerToken(text, i, end)) {
                        end++;
                    }
                    if (end == text.length() || !Character.isJavaIdentifierPart(text.codePointAt(end))) {
                        span(out, i, end, NUMBER_COLOR);
                    }
                    i = end;
                    // Do not color the apparent type/keyword inside a malformed number.
                    while (i < text.length() && Character.isJavaIdentifierPart(text.codePointAt(i))) {
                        i += Character.charCount(text.codePointAt(i));
                    }
                    continue;
                }
            }
            i += Character.charCount(cp);
        }
        return out;
    }

    private static boolean decimalDigit(int cp) {
        return cp >= '0' && cp <= '9';
    }

    private static boolean integerToken(String text, int begin, int end) {
        for (int i = begin; i < end; i++) {
            if (!decimalDigit(text.charAt(i)) && text.charAt(i) != '_') return false;
        }
        return true;
    }

    private static boolean identifierStartsAt(String text, int offset) {
        return offset < text.length() && Character.isJavaIdentifierStart(text.codePointAt(offset));
    }

    private static int identifierEnd(String text, int start) {
        int end = start;
        while (end < text.length() && Character.isJavaIdentifierPart(text.codePointAt(end))) {
            end += Character.charCount(text.codePointAt(end));
        }
        return end;
    }

    private static int quoteEnd(String text, int start, String quote) {
        for (int i = start; i < text.length(); i++) {
            char ch = text.charAt(i);
            if (ch == '\n' || ch == '\r') return -1;
            if (text.startsWith(quote, i)) return i + quote.length();
            if (ch == '\\' && i + 1 < text.length()) {
                char escaped = text.charAt(++i);
                if (escaped == '\n' || escaped == '\r') return -1;
            }
        }
        return -1;
    }

    private static int wordColor(String word) {
        switch (word) {
            case "boolean": case "byte": case "char": case "double": case "float":
            case "int": case "long": case "short": case "void": case "var":
                return TYPE;
            case "abstract": case "assert": case "break": case "case": case "catch":
            case "class": case "const": case "continue": case "default": case "do":
            case "else": case "enum": case "exports": case "extends": case "final":
            case "finally": case "for": case "goto": case "if": case "implements":
            case "import": case "instanceof": case "interface": case "module": case "native":
            case "new": case "open": case "opens": case "package": case "permits":
            case "private": case "protected": case "public": case "record": case "requires":
            case "return": case "sealed": case "static": case "strictfp": case "super":
            case "switch": case "synchronized": case "this": case "throw": case "throws":
            case "to": case "transient": case "transitive": case "try": case "uses":
            case "volatile": case "when": case "while": case "with": case "yield":
            case "provides": case "true": case "false": case "null":
                return KEYWORD;
            default:
                // Type names are a naming-convention hint; no symbol table is available.
                int initial = word.codePointAt(0);
                return Character.isUpperCase(initial)
                        && (word.length() == Character.charCount(initial)
                            || word.codePoints().skip(1).anyMatch(Character::isLowerCase))
                        ? TYPE : 0;
        }
    }

    private static void span(SpannableString out, int begin, int end, int color) {
        out.setSpan(new ForegroundColorSpan(color), begin, end, Spannable.SPAN_EXCLUSIVE_EXCLUSIVE);
    }
}
