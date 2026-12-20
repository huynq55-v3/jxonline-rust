-- map_helper.lua (Vệ binh thành môn & hướng dẫn tân thủ, bỏ sự kiện VNG)

function map_help()
    Talk(1, "", "Vệ binh Thành môn: Xung quanh các đại thành thị và thôn trấn đều có bãi luyện công phù hợp theo từng cấp độ, thiếu hiệp có thể hỏi Xa Phu để di chuyển nhanh.")
end

function skill_help()
    Talk(1, "", "Vệ binh Thành môn: Đạt cấp 10 có thể đến gặp đệ tử tiếp dẫn các môn phái để gia nhập và học võ công bản môn.")
end

function main(sel)
    if default_talk then
        default_talk()
    else
        Say("Vệ binh Thành môn: Thành trì trọng địa, thiếu hiệp hành tẩu xin chú ý an toàn!", 2,
            "Hướng dẫn bản đồ/map_help",
            "Kết thúc đối thoại/no")
    end
end

function no()
end
