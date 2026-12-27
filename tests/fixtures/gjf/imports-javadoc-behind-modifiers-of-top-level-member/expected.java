import a.BehindClass;
import a.BlockComment;
import a.Declarators;
import a.Field;
import a.Keywords;
import a.Markdown;
import a.Method;
import a.TwoAnnotations;
import a.TypeParameters;

@X
/** {@link Field} */
int a;

public
/** {@link Method} */
void b() {}

@X @Y
/** {@link TwoAnnotations} */
int c;

@X
/** {@link TypeParameters} */
<T> void d() {}

/* a */ @X
/** {@link BlockComment} */
int e;

class F {}

@X
/** {@link BehindClass} */
int g;

@X
/** {@link Declarators} */
int h = 1, i;

@X
/// {@link Markdown}
int j;

static final
/** {@link Keywords} */
String[] k = {};

@X
<T>
    /** {@link BehindTypeParameters} */
    void l() {}

/** a */
@X
/** {@link BothComments} */
int m;

@X
/** {@link BetweenAnnotations} */
@Y
int n;

@X
/** {@link EmptyBehind} */
/**/
int o;

/**/ @X
/** {@link EmptyBefore} */
int p;

class Q {
  @X
  /** {@link Nested} */
  int q;
}

@X
/** {@link Type} */
class R {}
