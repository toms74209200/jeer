/** {@link InPackage} */ /**/ package p;

import a.InPackage;
import a.OnType;
import a.OnTypeOnLines;
import a.OnField;
import a.OnMethod;
import a.OnConstructor;
import a.OnConstant;
import a.OnLocalType;
import a.BeforeLineComment;
import a.InMarkdown;
import a.BeforeStars;
import a.BeforeBlank;
import a.KeptBeforeBlock;
import a.KeptAfterEmpty;
import a.KeptBeforeAnnotation;
import a.KeptBeforeModifier;

/** {@link OnType} */ /**/ class A {
  /** {@link OnField} */ /**/ int x;

  /** {@link OnConstructor} */ /**/ A() {}

  /** {@link OnMethod} */ /**/ void f() {
    /** {@link OnLocalType} */ /**/ class C {}
  }
}

/** {@link OnTypeOnLines} */
/**/
enum E {
  /** {@link OnConstant} */ /**/ X
}

/** {@link BeforeLineComment} */
// c
/**/
class F {}

/// {@link InMarkdown}
/**/
class G {}

/** {@link BeforeStars} */ /***/ class H {}

/** {@link BeforeBlank} */ /** */ class I {}

/** {@link KeptBeforeBlock} */ /* */ class J {}

/**/ /** {@link KeptAfterEmpty} */ class K {}

/** {@link KeptBeforeAnnotation} */ @X /**/ class L {}

/** {@link KeptBeforeModifier} */ public /**/ class M {}
