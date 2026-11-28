/// Where [pageIndex] (0-based) sits in a chapter of [total] pages.
double pageFraction(int pageIndex, int total) => (pageIndex + 1) / total;

/// [pageFraction] as a whole percent, rounded down.
int pagePercent(int pageIndex, int total) => (pageIndex + 1) * 100 ~/ total;
