import a.IntoBullet;
import a.IntoNumber;
import a.IntoQuote;
import a.OverBlankLine;
import a.OverHeading;
import a.OverParamHeading;
import a.OverSinceHeading;
import a.OverThrowsHeading;
import a.QuoteDeep;

class A {
  /// [IntoQuote#f(int,
  /// > int)]
  int intoQuote;

  /// [OverBlankLine#f(int,
  ///
  /// int)]
  int overBlankLine;

  /// [IntoBullet#f(int,
  /// - int)]
  int intoBullet;

  /// [IntoNumber#f(int,
  /// 1. int)]
  int intoNumber;

  /// # [OverHeading#f(int,
  /// int)]
  int overHeading;

  /// @since # [OverSinceHeading#f(int,
  /// int)]
  int overSinceHeading;

  /// @param c # [OverParamHeading#f(int,
  /// int)]
  int overParamHeading;

  /// @throws Exception # [OverThrowsHeading#f(int,
  /// int)]
  int overThrowsHeading;

  /// [QuoteDeep#f(int,
  ///     > int)]
  int quoteDeep;
}
