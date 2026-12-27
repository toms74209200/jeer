import a.BehindClass;
import a.BehindTypeParameters;
import a.BetweenAnnotations;
import a.BlockComment;
import a.BothComments;
import a.Declarators;
import a.EmptyBefore;
import a.EmptyBehind;
import a.Field;
import a.Keywords;
import a.Markdown;
import a.Method;
import a.Nested;
import a.TwoAnnotations;
import a.Type;
import a.TypeParameters;

@X /** {@link Field} */ int a;
public /** {@link Method} */ void b() {}
@X @Y /** {@link TwoAnnotations} */ int c;
@X /** {@link TypeParameters} */ <T> void d() {}
/* a */ @X /** {@link BlockComment} */ int e;
class F {}
@X /** {@link BehindClass} */ int g;
@X /** {@link Declarators} */ int h = 1, i;
@X
/// {@link Markdown}
int j;
static final /** {@link Keywords} */ String[] k = {};
@X <T> /** {@link BehindTypeParameters} */ void l() {}
/** a */ @X /** {@link BothComments} */ int m;
@X /** {@link BetweenAnnotations} */ @Y int n;
@X /** {@link EmptyBehind} */ /**/ int o;
/**/ @X /** {@link EmptyBefore} */ int p;
class Q { @X /** {@link Nested} */ int q; }
@X /** {@link Type} */ class R {}
