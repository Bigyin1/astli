// Assignments align across compatible arms and adjacent ifs.
module conditional_registers;
  always_ff @(posedge clk_i) begin
    if (load_a_i)
      a_q<=a_d;
    else
      a_q<=0;
    if (load_b_i) begin
      long_register_q<=b_d;
      b_q<=c_d;
    end else begin
      clear_bus_q<=0;
    end

    if (load_c_i)
      c_q<=c_d;
    if (load_d_i)
      priority_q<=d_d;
    if (override_i)
      value=override_value;

    if (enable_i) begin
      if (load_x_i)
        x_q<=x_d;
      if (load_y_i) begin
        longer_value_q<=y_d;
      end
    end
    if (flag_i)
      flag_q<=flag_d;
    $display("flags");
    if (clear_i)
      double_word_flag_q<=0;

    if (clear_a_i) a_q<=0;
    if (clear_b_i) long_register_q<=0;
  end

  always_comb begin
    if (use_a_i) x=b_d;
    else fallback=0;
    if (use_b_i) wider=b_d;
    else fallback_value=0;

    if (use_a_i)
      x=a_d;
    else
      y=0;
    if (use_b_i)
      q+=b_d;
    else
      default_y<=0;
  end

  always_ff @(posedge clk_i) begin
    if (load_b_i) begin
      long_register_q<=b_d;
      b_q<=c_d;
    end else begin
      clear_bus_q<=0;
    end
  end
endmodule
