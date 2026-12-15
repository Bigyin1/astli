// Mixed operators share the same column at the same indentation.
(* astli_fmt_regions *)
module accumulators;
  // Updates
    always_comb begin
      if (clear_i)
        total=0;
      else if (add_i)
        total+=delta;
      else if (set_i)
        flags[idx]|=mask;
      else
        x>>>=1;

      if (first) begin
        a+=1;
        flags&=mask;
      end else if (second)
        long_count-=2;
      else if (third) begin
        b=0;
        q<<=1;
      end else begin
        ctrl.mode^=bits;
      end

      if (load_i) a+=delta;
      if (set_i) status|=mask;
      if (reset_i) value=0;

      if (enable) begin
        if (load_i)
          a+=delta;
        else
          flags|=mask;
        if (reset_i) begin
          accum=0;
          bits[idx]^=1;
        end else begin
          v>>=1;
        end
      end
    end

  always_ff @(posedge clk_i) begin
    if (load_i)
      q<=d;
    else if (advance_i)
      credits+=1;

    // A call and an inline assignment each interrupt the indented run.
    if (first)
      a|=mask;
    else if (second)
      notify();
    else if (third)
      longer=0;
    else if (fourth) z+=1;
    else
      b-=1;
  end
endmodule
